//! Offline validation and compilation of scope documents (D-01, SCOPE-02 / 05 / 06).
//!
//! [`compile_scope`] is the one function that decides whether a scope may take effect: it
//! cross-checks every role against the ontology, the profile bindings and the declared
//! principal attributes, compiles each `rowFilter` with
//! [`ontoforge_expr::compile_row_filter`], and reports every problem it finds instead of
//! stopping at the first one. A scope with any error does not take effect as a whole.
//!
//! [`CompiledScope::for_principal`] then resolves one caller: the roles bound to its id or
//! to one of its groups (D-02), merged per object type with [`merge`] (ADR-0018).

use std::collections::{BTreeMap, BTreeSet};

use ontoforge_engine::config::AuthConfig;
use ontoforge_expr::{PredContext, PredIssue, compile_row_filter};
use ontoforge_schema::diag::{Diagnostic, SourceLocation, codes, did_you_mean, sort_diagnostics};
use ontoforge_schema::ir::{
    ActionTypeName, AttrType, Collation, ManagementPermission, ObjectType, ObjectTypeName,
    Ontology, ProfileName, PropertyName, ResourceSelector, Role, RoleName, ScopeSet, SqlLevel,
    Subject, Toolset, TypeGrant,
};
use ontoforge_schema::loader::SourceMap;
use ontoforge_schema::loader::sourcemap::{DefKey, DefKind, Part, Seg};

use super::coverage::criteria_coverage;
use super::merge::{RoleTypeGrant, TypeScope, merge};
use crate::authn::Principal;

/// Everything `compile_scope` cross-checks a scope against.
pub struct ScopeInputs<'a> {
    pub ontology: &'a Ontology,
    /// The selected deployment profile; `None` falls back to the manifest's default.
    pub profile: Option<&'a ProfileName>,
    /// Declared principal attributes (`[auth.principal_attrs]`).
    pub attrs: &'a BTreeMap<String, AttrType>,
    pub scope: &'a ScopeSet,
    /// Positions of the scope documents; `None` for roles read back from the system library,
    /// whose diagnostics then carry no file position.
    pub sources: Option<&'a SourceMap>,
}

/// A role with its row predicates compiled.
#[derive(Debug, Clone)]
pub struct CompiledRole {
    pub role: Role,
    pub types: BTreeMap<ObjectTypeName, RoleTypeGrant>,
}

/// A validated scope: roles with compiled predicates, and who holds them.
#[derive(Debug, Clone)]
pub struct CompiledScope {
    pub roles: BTreeMap<RoleName, CompiledRole>,
    pub bindings: BTreeMap<RoleName, Vec<Subject>>,
}

/// What one principal may see and do after all its roles are merged.
///
/// A type missing from `types` is invisible to the principal (fail-closed, SCOPE-05).
#[derive(Debug, Clone, Default)]
pub struct PrincipalScope {
    pub roles: BTreeSet<RoleName>,
    pub types: BTreeMap<ObjectTypeName, TypeScope>,
    pub actions: BTreeSet<ActionTypeName>,
    pub sql_levels: BTreeSet<SqlLevel>,
    pub l2_catalogs: BTreeSet<String>,
    pub l2_schemas: BTreeSet<String>,
    pub toolsets: BTreeSet<Toolset>,
}

/// The effective management grants of one principal: the union of the `management`
/// entries over every role bound to it (direct user bindings and group bindings
/// alike, D-02).
///
/// A type adjacent to [`PrincipalScope`], not a field of it: `PrincipalScope`
/// literals are constructed across the workspace, and the management grants are
/// a pure function of the compiled scope plus the principal — nothing is cached
/// and no authorization result is ever stored on the business scope. Empty grants
/// mean no management access at all; there is no implicit admin.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ManagementGrants {
    selectors: BTreeMap<ManagementPermission, BTreeSet<ResourceSelector>>,
}

impl ManagementGrants {
    /// Whether the principal holds `permission` on `resource_key`: some bound role
    /// grants the permission with a selector that covers the key. Flat lattice —
    /// `All` covers every key, `Exact(k)` covers exactly `k`, nothing else.
    #[must_use]
    pub fn management_allows(&self, permission: ManagementPermission, resource_key: &str) -> bool {
        self.selectors.get(&permission).is_some_and(|selectors| {
            selectors
                .iter()
                .any(|selector| selector.covers(resource_key))
        })
    }

    /// No grants at all.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.selectors.is_empty()
    }
}

/// Validates `inputs.scope` against the ontology and compiles it.
///
/// # Errors
///
/// Every problem found, sorted by file, line, column and code.
pub fn compile_scope(inputs: &ScopeInputs<'_>) -> Result<CompiledScope, Vec<Diagnostic>> {
    let mut diagnostics = Vec::new();
    let mut roles = BTreeMap::new();
    for (name, role) in &inputs.scope.roles {
        let at = Locator {
            sources: inputs.sources,
            def: DefKey {
                kind: DefKind::Role,
                api_name: name.as_str().to_owned(),
            },
        };
        let types = check_role(inputs, role, &at, &mut diagnostics);
        roles.insert(
            name.clone(),
            CompiledRole {
                role: role.clone(),
                types,
            },
        );
    }
    for name in inputs.scope.bindings.keys() {
        if !inputs.scope.roles.contains_key(name) {
            let at = Locator {
                sources: inputs.sources,
                def: DefKey {
                    kind: DefKind::RoleBinding,
                    api_name: name.as_str().to_owned(),
                },
            };
            diagnostics.push(Diagnostic::error(
                codes::V21,
                format!("RoleBinding refers to role `{name}`, which is not defined"),
                &at.at(&[key("role")], Part::Value),
            ));
        }
    }
    if diagnostics.is_empty() {
        let bindings = inputs
            .scope
            .bindings
            .iter()
            .map(|(name, binding)| (name.clone(), binding.subjects.clone()))
            .collect();
        Ok(CompiledScope { roles, bindings })
    } else {
        sort_diagnostics(&mut diagnostics);
        Err(diagnostics)
    }
}

/// Finds the YAML position of a part of one role; an unknown position (no source map)
/// gives the all-zero location, i.e. a diagnostic without a file position.
struct Locator<'a> {
    sources: Option<&'a SourceMap>,
    def: DefKey,
}

impl Locator<'_> {
    fn at(&self, path: &[Seg], part: Part) -> SourceLocation {
        match self.sources {
            Some(sources) => sources.locate(&self.def, path, part),
            None => SourceLocation {
                file: String::new(),
                line: 0,
                column: 0,
                offset: 0,
                length: 0,
            },
        }
    }
}

fn key(name: &str) -> Seg {
    Seg::Key(name.to_owned())
}

/// Checks one role and returns the grants that compiled.
fn check_role(
    inputs: &ScopeInputs<'_>,
    role: &Role,
    at: &Locator<'_>,
    out: &mut Vec<Diagnostic>,
) -> BTreeMap<ObjectTypeName, RoleTypeGrant> {
    let mut grants = BTreeMap::new();
    for (type_name, grant) in &role.object_types {
        let Some(object) = inputs.ontology.object_types.get(type_name.as_str()) else {
            let candidates = inputs
                .ontology
                .object_types
                .keys()
                .map(ObjectTypeName::as_str);
            let mut d = Diagnostic::error(
                codes::V21,
                format!(
                    "role `{}` grants unknown object type `{type_name}`",
                    role.api_name
                ),
                &at.at(&[key("objectTypes"), key(type_name.as_str())], Part::Key),
            );
            if let Some(near) = did_you_mean(type_name.as_str(), candidates) {
                d = d.with_help(format!("did you mean `{near}`?"));
            }
            out.push(d);
            continue;
        };
        let properties = check_properties(role, type_name, object, grant, at, out);
        let row = grant
            .row_filter
            .as_deref()
            .and_then(|src| compile_filter(inputs, role, type_name, object, src, at, out));
        grants.insert(type_name.clone(), RoleTypeGrant { properties, row });
    }
    check_actions(inputs, role, at, out);
    check_sql_grants(role, at, out);
    grants
}

/// Every granted action exists, and the role can read what its criteria read (ONT-V23).
fn check_actions(
    inputs: &ScopeInputs<'_>,
    role: &Role,
    at: &Locator<'_>,
    out: &mut Vec<Diagnostic>,
) {
    let position = |name: &ActionTypeName| {
        let index = role.actions.iter().position(|a| a == name).unwrap_or(0);
        at.at(&[key("actions"), Seg::Index(index)], Part::Value)
    };
    for name in &role.actions {
        if inputs.ontology.action_types.contains_key(name.as_str()) {
            continue;
        }
        let candidates = inputs
            .ontology
            .action_types
            .keys()
            .map(ActionTypeName::as_str);
        let mut d = Diagnostic::error(
            codes::V21,
            format!("role `{}` grants unknown action `{name}`", role.api_name),
            &position(name),
        );
        if let Some(near) = did_you_mean(name.as_str(), candidates) {
            d = d.with_help(format!("did you mean `{near}`?"));
        }
        out.push(d);
    }
    out.extend(criteria_coverage(role, inputs.ontology, &position));
}

/// `sql:raw` and L2 access need the `raw` SQL level; L2 schemas are `catalog.schema`.
fn check_sql_grants(role: &Role, at: &Locator<'_>, out: &mut Vec<Diagnostic>) {
    let raw = role.sql_levels.contains(&SqlLevel::Raw);
    if !raw {
        for (i, toolset) in role.toolsets.iter().enumerate() {
            if *toolset == Toolset::SqlRaw {
                out.push(Diagnostic::error(
                    codes::V21,
                    format!(
                        "role `{}` has toolset `sql:raw` but `sqlLevels` does not include `raw`",
                        role.api_name
                    ),
                    &at.at(&[key("toolsets"), Seg::Index(i)], Part::Value),
                ));
            }
        }
        if !role.l2.catalogs.is_empty() || !role.l2.schemas.is_empty() {
            out.push(Diagnostic::error(
                codes::V21,
                format!(
                    "role `{}` grants L2 catalogs or schemas but `sqlLevels` does not include `raw`",
                    role.api_name
                ),
                &at.at(&[key("l2")], Part::Key),
            ));
        }
    }
    for (i, schema) in role.l2.schemas.iter().enumerate() {
        let well_formed = schema.split_once('.').is_some_and(|(catalog, name)| {
            !catalog.is_empty() && !name.is_empty() && !name.contains('.')
        });
        if !well_formed {
            out.push(Diagnostic::error(
                codes::V21,
                format!(
                    "role `{}` lists L2 schema `{schema}`, which is not of the form `catalog.schema`",
                    role.api_name
                ),
                &at.at(&[key("l2"), key("schemas"), Seg::Index(i)], Part::Value),
            ));
        }
    }
}

/// The property allow-list of one grant: every name exists, none repeats, the primary key
/// is in it (orchestrator decision 4).
fn check_properties(
    role: &Role,
    type_name: &ObjectTypeName,
    object: &ObjectType,
    grant: &TypeGrant,
    at: &Locator<'_>,
    out: &mut Vec<Diagnostic>,
) -> BTreeSet<PropertyName> {
    let mut allowed = BTreeSet::new();
    for (i, property) in grant.properties.iter().enumerate() {
        let location = at.at(
            &[
                key("objectTypes"),
                key(type_name.as_str()),
                key("properties"),
                Seg::Index(i),
            ],
            Part::Value,
        );
        if !object.properties.contains_key(property.as_str()) {
            let candidates = object.properties.keys().map(PropertyName::as_str);
            let mut d = Diagnostic::error(
                codes::V21,
                format!(
                    "role `{}` lists unknown property `{property}` of `{type_name}`",
                    role.api_name
                ),
                &location,
            );
            if let Some(near) = did_you_mean(property.as_str(), candidates) {
                d = d.with_help(format!("did you mean `{near}`?"));
            }
            out.push(d);
        } else if !allowed.insert(property.clone()) {
            out.push(Diagnostic::error(
                codes::V21,
                format!(
                    "role `{}` lists property `{property}` of `{type_name}` more than once",
                    role.api_name
                ),
                &location,
            ));
        }
    }
    if !allowed.contains(&object.primary_key) {
        out.push(
            Diagnostic::error(
                codes::V21,
                format!(
                    "role `{}` does not list the primary key `{}` of `{type_name}`",
                    role.api_name, object.primary_key
                ),
                &at.at(
                    &[
                        key("objectTypes"),
                        key(type_name.as_str()),
                        key("properties"),
                    ],
                    Part::Value,
                ),
            )
            .with_help("every property allow-list must contain the primary key"),
        );
    }
    allowed
}

/// Compiles a `rowFilter`; every problem becomes an ONT-V22 at the filter's value.
fn compile_filter(
    inputs: &ScopeInputs<'_>,
    role: &Role,
    type_name: &ObjectTypeName,
    object: &ObjectType,
    src: &str,
    at: &Locator<'_>,
    out: &mut Vec<Diagnostic>,
) -> Option<ontoforge_expr::Pred> {
    let location = at.at(
        &[
            key("objectTypes"),
            key(type_name.as_str()),
            key("rowFilter"),
        ],
        Part::Value,
    );
    let cx = PredContext {
        object_type: object,
        attrs: inputs.attrs,
    };
    match compile_row_filter(src, &cx) {
        Ok(pred) => {
            let clean = check_collation(inputs, role, type_name, &pred, &location, out);
            clean.then_some(pred)
        }
        Err(issues) => {
            out.extend(
                issues
                    .iter()
                    .map(|issue| filter_diagnostic(role, type_name, issue, &location)),
            );
            None
        }
    }
}

/// D-08: a predicate that reads a column the selected profile declares `caseInsensitive`
/// is refused, because the list path pushes the predicate down to Trino, where its string
/// comparison would widen the match. Returns `false` when it found such a column. Without
/// a selected profile (and no `defaultProfile`) there is nothing to check against.
fn check_collation(
    inputs: &ScopeInputs<'_>,
    role: &Role,
    type_name: &ObjectTypeName,
    pred: &ontoforge_expr::Pred,
    location: &SourceLocation,
    out: &mut Vec<Diagnostic>,
) -> bool {
    let Some(profile) = inputs.profile.or(inputs.ontology.default_profile.as_ref()) else {
        return true;
    };
    let Some(binding) = inputs
        .ontology
        .profile_bindings(profile)
        .and_then(|bindings| bindings.objects.get(type_name.as_str()))
    else {
        return true;
    };
    let mut clean = true;
    for property in pred.referenced_properties() {
        let collation = binding
            .columns
            .get(property.as_str())
            .and_then(|column| column.collation);
        if collation == Some(Collation::CaseInsensitive) {
            clean = false;
            out.push(
                Diagnostic::error(
                    codes::V22,
                    format!(
                        "rowFilter of role `{}` on `{type_name}` reads `{property}`, which profile \
                         `{profile}` declares `collation: caseInsensitive` (D-08)",
                        role.api_name
                    ),
                    location,
                )
                .with_help(
                    "case-insensitive columns cannot be compared in pushed-down predicates (D-08); \
                     remove the reference or declare the column caseSensitive",
                ),
            );
        }
    }
    clean
}

fn filter_diagnostic(
    role: &Role,
    type_name: &ObjectTypeName,
    issue: &PredIssue,
    location: &SourceLocation,
) -> Diagnostic {
    let place = match issue.pos {
        Some((line, column)) => format!(" (at {line}:{column} in expression)"),
        None => String::new(),
    };
    Diagnostic::error(
        codes::V22,
        format!(
            "rowFilter of role `{}` on `{type_name}`: {}{place}",
            role.api_name, issue.message
        ),
        location,
    )
}

impl CompiledScope {
    /// Resolves the roles of `principal` and merges them.
    ///
    /// A role applies when one of its subjects is the principal's id or one of its groups
    /// (D-02); a role reached through several subjects counts once. An object type no
    /// applicable role grants is absent from the result.
    #[must_use]
    pub fn for_principal(&self, principal: &Principal) -> PrincipalScope {
        let holds = |subject: &Subject| match subject {
            Subject::User(id) => id == principal.id.as_str(),
            Subject::Group(group) => principal.groups.contains(group),
        };
        let mut scope = PrincipalScope::default();
        let mut grants: BTreeMap<ObjectTypeName, Vec<RoleTypeGrant>> = BTreeMap::new();
        for (name, subjects) in &self.bindings {
            let Some(compiled) = self.roles.get(name) else {
                continue;
            };
            if !subjects.iter().any(holds) || !scope.roles.insert(name.clone()) {
                continue;
            }
            for (type_name, grant) in &compiled.types {
                grants
                    .entry(type_name.clone())
                    .or_default()
                    .push(grant.clone());
            }
            let role = &compiled.role;
            scope.actions.extend(role.actions.iter().cloned());
            scope.sql_levels.extend(role.sql_levels.iter().copied());
            scope.l2_catalogs.extend(role.l2.catalogs.iter().cloned());
            scope.l2_schemas.extend(role.l2.schemas.iter().cloned());
            scope.toolsets.extend(role.toolsets.iter().copied());
        }
        scope.types = grants
            .into_iter()
            .filter_map(|(type_name, list)| merge(&list).map(|merged| (type_name, merged)))
            .collect();
        scope
    }

    /// The effective management grants of `principal`: the union of the `management`
    /// entries over every role bound to its id or one of its groups (the same
    /// resolution [`CompiledScope::for_principal`] applies). A pure function of the
    /// compiled scope and the principal — no I/O, no caching.
    #[must_use]
    pub fn management_for_principal(&self, principal: &Principal) -> ManagementGrants {
        let holds = |subject: &Subject| match subject {
            Subject::User(id) => id == principal.id.as_str(),
            Subject::Group(group) => principal.groups.contains(group),
        };
        let mut grants = ManagementGrants::default();
        for (name, subjects) in &self.bindings {
            let Some(compiled) = self.roles.get(name) else {
                continue;
            };
            if !subjects.iter().any(&holds) {
                continue;
            }
            for grant in &compiled.role.management {
                grants
                    .selectors
                    .entry(grant.permission)
                    .or_default()
                    .extend(grant.resources.iter().cloned());
            }
        }
        grants
    }

    /// The properties each object type's row predicates read, over all roles. Types whose
    /// roles have no row predicate, or none that reads a property, are left out.
    #[must_use]
    pub fn row_filter_properties(&self) -> BTreeMap<ObjectTypeName, BTreeSet<PropertyName>> {
        let mut out: BTreeMap<ObjectTypeName, BTreeSet<PropertyName>> = BTreeMap::new();
        for compiled in self.roles.values() {
            for (type_name, grant) in &compiled.types {
                let Some(row) = &grant.row else { continue };
                let read = row.referenced_properties();
                if !read.is_empty() {
                    out.entry(type_name.clone()).or_default().extend(read);
                }
            }
        }
        out
    }
}

/// The declared principal attributes and their types.
#[must_use]
pub fn attr_types(cfg: Option<&AuthConfig>) -> BTreeMap<String, AttrType> {
    cfg.map(|c| {
        c.principal_attrs
            .iter()
            .map(|(name, attr)| (name.clone(), attr.ty))
            .collect()
    })
    .unwrap_or_default()
}
