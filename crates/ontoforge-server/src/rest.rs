use std::collections::BTreeMap;
use std::sync::Arc;

use axum::body::{Body, to_bytes};
use axum::extract::{Extension, Path, Request, State, rejection::PathRejection};
use axum::http::{HeaderMap, StatusCode, Uri};
use axum::response::Response;
use ontoforge_action::{ActionItem, ActionLimits, ActionOutcome, ActionRequest, ActionService};
use ontoforge_api::dto as wire;
use ontoforge_engine::Engine;
use ontoforge_query::aggregate::{AggregateCapabilities, AggregateLimits};
use ontoforge_query::ast;
use ontoforge_query::compile::{CompileLimits, ValidatedQuery};
use ontoforge_query::{ObjectSet, QueryRequest, QueryService};
use ontoforge_schema::ir::{ObjectTypeName, PropertyName};
use ontoforge_storage::history::{CallerKind, HistoryRequest};
use ontoforge_storage::value::PropertyValue;
use serde_json::{Value, json};

use crate::{ServerHost, ServerLimits, context, error};

pub async fn ontology<E: Engine + Send + Sync + 'static>(
    State(host): State<Arc<ServerHost<E>>>,
    request: Request,
) -> Response {
    let headers = request.headers().clone();
    let invalid = request.uri().query().is_some_and(|query| !query.is_empty())
        || to_bytes(request.into_body(), 1)
            .await
            .map_or(true, |body| !body.is_empty());
    let (ctx, request_id) = match context::context_from_headers(&host, headers, "ontology").await {
        Ok(value) => value,
        Err(response) => return response,
    };
    if invalid {
        return error::wire(
            StatusCode::BAD_REQUEST,
            "INVALID_REQUEST",
            "ontology",
            &request_id,
        );
    }
    let mut object_types = Vec::new();
    for (name, ty) in &ctx.active.ontology.object_types {
        if ty.hidden || !ctx.scope.types.contains_key(name) {
            continue;
        }
        let scope = &ctx.scope.types[name];
        let properties = ty
            .properties
            .iter()
            .filter(|(property, _)| scope.columns.contains_key(*property))
            .map(|(property, def)| wire::PropertyMetadata {
                api_name: property.to_string(),
                r#type: format!("{:?}", def.base_type),
                required: def.required,
                display_name: def.display_name.clone(),
                description: def.description.clone(),
            })
            .collect();
        object_types.push(wire::ObjectMetadata {
            api_name: name.to_string(),
            display_name: ty.display_name.clone(),
            description: ty.description.clone(),
            aliases: ty.aliases.clone(),
            primary_key: ty.primary_key.to_string(),
            title_key: ty.effective_title_key().to_string(),
            properties,
        });
    }
    let links = ctx
        .active
        .ontology
        .link_types
        .values()
        .filter(|link| {
            ctx.scope.types.contains_key(&link.from.object_type)
                && ctx.scope.types.contains_key(&link.to.object_type)
        })
        .map(|link| wire::LinkMetadata {
            api_name: link.api_name.to_string(),
            display_name: link.display_name.clone(),
            description: link.description.clone(),
            from: link.from.object_type.to_string(),
            to: link.to.object_type.to_string(),
        })
        .collect();
    let actions = ctx
        .active
        .ontology
        .action_types
        .values()
        .filter(|action| ctx.scope.actions.contains(&action.api_name))
        .map(|action| wire::ActionMetadata {
            api_name: action.api_name.to_string(),
            display_name: action.display_name.clone(),
            description: action.description.clone(),
        })
        .collect();
    error::response(
        StatusCode::OK,
        &request_id,
        json!(wire::Metadata {
            api_name: ctx.active.ontology.api_name.to_string(),
            display_name: ctx.active.ontology.display_name.clone(),
            description: ctx.active.ontology.description.clone(),
            object_types,
            links,
            actions,
            def_version: ctx.active.def_version,
            engine_status: match host.engine.status().await {
                ontoforge_engine::EngineStatus::Available => wire::EngineAvailability::Available,
                ontoforge_engine::EngineStatus::Unavailable { .. } =>
                    wire::EngineAvailability::Unavailable,
            }
        }),
    )
}

pub async fn object<E: Engine + Send + Sync + 'static>(
    State(host): State<Arc<ServerHost<E>>>,
    Extension(limits): Extension<ServerLimits>,
    Extension(trace): Extension<context::RequestTrace>,
    path: Result<Path<(String, String)>, PathRejection>,
    request: Request,
) -> Response {
    let Ok(Path((api_name, pk_text))) = path else {
        return error::json_rejection("objects", &ulid::Ulid::generate().to_string());
    };
    let headers = request.headers().clone();
    let invalid = request.uri().query().is_some_and(|query| !query.is_empty())
        || to_bytes(request.into_body(), 1)
            .await
            .map_or(true, |body| !body.is_empty());
    let (ctx, request_id) = match context::context_from_headers(&host, headers, &api_name).await {
        Ok(value) => value,
        Err(response) => return response,
    };
    if invalid {
        return error::wire(
            StatusCode::BAD_REQUEST,
            "INVALID_REQUEST",
            &api_name,
            &request_id,
        );
    }
    let Some(ty) = ctx.active.ontology.object_types.get(api_name.as_str()) else {
        return error::wire(StatusCode::NOT_FOUND, "NOT_FOUND", &api_name, &request_id);
    };
    let pk = match ty.properties.get(&ty.primary_key).map(|p| p.base_type) {
        Some(
            ontoforge_schema::ir::BaseType::String
            | ontoforge_schema::ir::BaseType::Date
            | ontoforge_schema::ir::BaseType::Timestamp,
        ) => Value::String(pk_text),
        _ => serde_json::from_str(&pk_text).unwrap_or(Value::String(pk_text)),
    };
    let Ok(object_type) = ObjectTypeName::try_from(api_name.clone()) else {
        return error::wire(StatusCode::NOT_FOUND, "NOT_FOUND", &api_name, &request_id);
    };
    let engine = context::ScopedEngine {
        inner: &*host.engine,
        trace: &trace,
        limits,
        drift: &ctx.drift,
        purpose: context::EnginePurpose::Query,
    };
    let execution = QueryService {
        principal: &ctx.principal,
        scope: &ctx.scope,
        active: Arc::clone(&ctx.active),
        engine: &engine,
        store: &host.store,
        limits: limits.execution,
        tokens: &host.tokens,
    }
    .execute_audited_observed(
        QueryRequest {
            set: ObjectSet::Pk { object_type, pk },
            select: ty.properties.keys().cloned().collect(),
        },
        |id| trace.reserved(id),
    )
    .await;
    let id = execution.request_id.as_deref().unwrap_or(&request_id);
    match execution.result {
        Ok(page) if page.truncated => query_failure(
            &ontoforge_query::QueryError::CostExceeded,
            &trace,
            &api_name,
            id,
        ),
        Ok(page) => page.rows.into_iter().next().map_or_else(
            || error::wire(StatusCode::NOT_FOUND, "NOT_FOUND", &api_name, id),
            |row| error::response(StatusCode::OK, id, json!(row)),
        ),
        Err(e) => query_failure(&e, &trace, &api_name, id),
    }
}

pub async fn query<E: Engine + Send + Sync + 'static>(
    State(host): State<Arc<ServerHost<E>>>,
    Extension(limits): Extension<ServerLimits>,
    Extension(trace): Extension<context::RequestTrace>,
    headers: axum::http::HeaderMap,
    uri: axum::http::Uri,
    body: Body,
) -> Response {
    let (ctx, request_id, body) = match body_context(&host, headers, body, "query", limits).await {
        Ok(value) => value,
        Err(response) => return response,
    };
    if uri.query().is_some_and(|q| !q.is_empty()) {
        return error::json_rejection("query", &request_id);
    }
    let input: wire::QueryRequest = match serde_json::from_slice(&body) {
        Ok(value) => value,
        Err(_) => return error::json_rejection("query", &request_id),
    };
    let Ok(set) = convert_set(input.set) else {
        return error::wire(
            StatusCode::BAD_REQUEST,
            "INVALID_QUERY",
            "query",
            &request_id,
        );
    };
    let Ok(select) = input
        .select
        .into_iter()
        .map(PropertyName::try_from)
        .collect::<Result<Vec<_>, _>>()
    else {
        return error::wire(
            StatusCode::BAD_REQUEST,
            "INVALID_QUERY",
            "query",
            &request_id,
        );
    };
    let Ok(order_by) = input
        .order_by
        .into_iter()
        .map(convert_order)
        .collect::<Result<Vec<_>, _>>()
    else {
        return error::wire(
            StatusCode::BAD_REQUEST,
            "INVALID_QUERY",
            "query",
            &request_id,
        );
    };
    let object_type = set.object_type().clone();
    let Some(scope) = ctx.scope.types.get(&object_type) else {
        return error::wire(StatusCode::NOT_FOUND, "NOT_FOUND", "query", &request_id);
    };
    let request_ast = QueryRequest { set, select };
    let page = ast::PageSpec {
        first: input.page.first,
        after: input.page.after,
    };
    let validated = match ValidatedQuery::new(
        request_ast,
        order_by,
        page,
        &ctx.active.ontology,
        scope,
        CompileLimits::default(),
    ) {
        Ok(value) => value,
        Err(e) => return error::wire(error::query_status(&e), e.code(), "query", &request_id),
    };
    let engine = context::ScopedEngine {
        inner: &*host.engine,
        trace: &trace,
        limits,
        drift: &ctx.drift,
        purpose: context::EnginePurpose::Query,
    };
    let result = QueryService {
        principal: &ctx.principal,
        scope: &ctx.scope,
        active: Arc::clone(&ctx.active),
        engine: &engine,
        store: &host.store,
        limits: limits.execution,
        tokens: &host.tokens,
    }
    .execute_list_audited_observed(&validated, |id| trace.reserved(id))
    .await;
    let request_id = result.request_id.as_deref().unwrap_or(&request_id);
    match result.result {
        Ok(value) => error::response(StatusCode::OK, request_id, json!(value)),
        Err(e) => query_failure(&e, &trace, "query", request_id),
    }
}

pub async fn aggregate<E: Engine + Send + Sync + 'static>(
    State(host): State<Arc<ServerHost<E>>>,
    Extension(limits): Extension<ServerLimits>,
    Extension(trace): Extension<context::RequestTrace>,
    headers: axum::http::HeaderMap,
    uri: axum::http::Uri,
    body: Body,
) -> Response {
    let (ctx, request_id, body) =
        match body_context(&host, headers, body, "aggregate", limits).await {
            Ok(value) => value,
            Err(response) => return response,
        };
    if uri.query().is_some_and(|q| !q.is_empty()) {
        return error::json_rejection("aggregate", &request_id);
    }
    let input: wire::AggregateRequest = match serde_json::from_slice(&body) {
        Ok(value) => value,
        Err(_) => return error::json_rejection("aggregate", &request_id),
    };
    let Ok(set) = convert_set(input.set) else {
        return error::wire(
            StatusCode::BAD_REQUEST,
            "INVALID_QUERY",
            "aggregate",
            &request_id,
        );
    };
    let Ok(group_by) = input
        .group_by
        .into_iter()
        .map(PropertyName::try_from)
        .collect::<Result<Vec<_>, _>>()
    else {
        return error::wire(
            StatusCode::BAD_REQUEST,
            "INVALID_QUERY",
            "aggregate",
            &request_id,
        );
    };
    let Ok(measures) = input
        .measures
        .into_iter()
        .map(convert_measure)
        .collect::<Result<Vec<_>, _>>()
    else {
        return error::wire(
            StatusCode::BAD_REQUEST,
            "INVALID_QUERY",
            "aggregate",
            &request_id,
        );
    };
    let engine = context::ScopedEngine {
        inner: &*host.engine,
        trace: &trace,
        limits,
        drift: &ctx.drift,
        purpose: context::EnginePurpose::Query,
    };
    let result = QueryService {
        principal: &ctx.principal,
        scope: &ctx.scope,
        active: Arc::clone(&ctx.active),
        engine: &engine,
        store: &host.store,
        limits: limits.execution,
        tokens: &host.tokens,
    }
    .execute_aggregate_audited_observed(
        ast::AggregateRequest {
            set,
            group_by,
            measures,
        },
        AggregateCapabilities::all_supported(),
        AggregateLimits::phase4_default(),
        |id| trace.reserved(id),
    )
    .await;
    let request_id = result.request_id.as_deref().unwrap_or(&request_id);
    match result.result {
        Ok(value) => error::response(StatusCode::OK, request_id, json!(value)),
        Err(e) => {
            if matches!(e, ontoforge_query::aggregate::AggregateError::Source)
                && let Some(response) = trace.source_failure("aggregate", request_id)
            {
                response
            } else {
                error::wire(
                    error::aggregate_status(&e),
                    error::aggregate_code(&e),
                    "aggregate",
                    request_id,
                )
            }
        }
    }
}

pub async fn action<E: Engine + Send + Sync + 'static>(
    State(host): State<Arc<ServerHost<E>>>,
    Extension(limits): Extension<ServerLimits>,
    Extension(permit): Extension<context::AdmissionPermit>,
    Path(action_name): Path<String>,
    headers: HeaderMap,
    uri: Uri,
    body: Body,
) -> Response {
    let (ctx, request_id, body) =
        match body_context_mutation(&host, headers, body, &action_name, limits).await {
            Ok(value) => value,
            Err(response) => return response,
        };
    if uri.query().is_some_and(|q| !q.is_empty()) {
        return error::json_rejection(&action_name, &request_id);
    }
    let input: wire::ActionRequest = match serde_json::from_slice(&body) {
        Ok(value) => value,
        Err(_) => return error::json_rejection(&action_name, &request_id),
    };
    let request = ActionRequest {
        action: action_name.clone(),
        command_id: input.command_id,
        items: input
            .items
            .into_iter()
            .map(|item| ActionItem {
                params: item.params.into_iter().collect(),
                expected_versions: item.expected_versions,
            })
            .collect(),
        validate_only: input.validate_only,
    };
    let Ok(action_limits) = ActionLimits::new(
        limits.execution.max_backfill_keys,
        limits.execution.max_backfill_keys,
        limits.max_body_bytes,
    ) else {
        return error::wire(
            StatusCode::SERVICE_UNAVAILABLE,
            "ACTION_UNAVAILABLE",
            &action_name,
            &request_id,
        );
    };
    if request.validate_only {
        let trace = context::RequestTrace::new();
        let engine = context::ScopedEngine {
            inner: &*host.engine,
            trace: &trace,
            limits,
            drift: &ctx.drift,
            purpose: context::EnginePurpose::Action,
        };
        let result = ActionService::new(&host.store, action_limits, &host.tokens)
            .with_engine(&engine)
            .execute_with_snapshot(&ctx.principal, &ctx.scope, &ctx.active, request)
            .await;
        return action_response(result, &action_name, &request_id);
    }

    let (sender, receiver) = tokio::sync::oneshot::channel();
    let owned_permit = permit.0.lock().unwrap().take();
    let task_host = Arc::clone(&host);
    let principal = ctx.principal;
    let scope = ctx.scope;
    let active = Arc::clone(&ctx.active);
    let drift = ctx.drift;
    let admitted = context::spawn_action(&host, async move {
        let _permit = owned_permit;
        let trace = context::RequestTrace::new();
        let engine = context::ScopedEngine {
            inner: &*task_host.engine,
            trace: &trace,
            limits,
            drift: &drift,
            purpose: context::EnginePurpose::Action,
        };
        let result = ActionService::new(&task_host.store, action_limits, &task_host.tokens)
            .with_engine(&engine)
            .execute_with_snapshot(&principal, &scope, &active, request)
            .await;
        let _ = sender.send(result);
    });
    if admitted.is_err() {
        return error::wire(
            StatusCode::SERVICE_UNAVAILABLE,
            "SHUTTING_DOWN",
            &action_name,
            &request_id,
        );
    }
    match tokio::time::timeout(limits.deadline, receiver).await {
        Ok(Ok(result)) => action_response(result, &action_name, &request_id),
        Ok(Err(_)) => error::wire(
            StatusCode::SERVICE_UNAVAILABLE,
            "ACTION_UNAVAILABLE",
            &action_name,
            &request_id,
        ),
        Err(_) => error::wire(
            StatusCode::GATEWAY_TIMEOUT,
            "DEADLINE_EXCEEDED",
            &action_name,
            &request_id,
        ),
    }
}

pub async fn command_result<E: Engine + Send + Sync + 'static>(
    State(host): State<Arc<ServerHost<E>>>,
    Path(command_id): Path<String>,
    headers: HeaderMap,
) -> Response {
    let (ctx, request_id) = match context::context_from_headers(&host, headers, "commands").await {
        Ok(value) => value,
        Err(response) => return response,
    };
    let Ok(command) = host
        .store
        .action_command(ctx.principal.id.as_str(), &command_id)
        .await
    else {
        return error::wire(StatusCode::NOT_FOUND, "NOT_FOUND", "commands", &request_id);
    };
    let Some(command) = command else {
        return error::wire(StatusCode::NOT_FOUND, "NOT_FOUND", "commands", &request_id);
    };
    match ActionService::new(&host.store, action_limits(), &host.tokens)
        .get_command_result_with_snapshot(
            &ctx.principal,
            &ctx.scope,
            &ctx.active,
            &command.action,
            &command_id,
        )
        .await
    {
        Ok(Some(receipt)) => error::response(StatusCode::OK, &request_id, receipt_json(&receipt)),
        _ => error::wire(StatusCode::NOT_FOUND, "NOT_FOUND", "commands", &request_id),
    }
}

#[expect(
    clippy::too_many_lines,
    reason = "history endpoint keeps snapshot and masking steps together"
)]
pub async fn history<E: Engine + Send + Sync + 'static>(
    State(host): State<Arc<ServerHost<E>>>,
    Extension(limits): Extension<ServerLimits>,
    Extension(trace): Extension<context::RequestTrace>,
    Path((object_type, pk_text)): Path<(String, String)>,
    headers: HeaderMap,
    uri: Uri,
) -> Response {
    let (ctx, request_id) = match context::context_from_headers(&host, headers, &object_type).await
    {
        Ok(value) => value,
        Err(response) => return response,
    };
    let query = url_query(uri.query());
    let limit = query
        .get("limit")
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(100);
    let before_seq = query.get("beforeSeq").and_then(|v| v.parse::<i64>().ok());
    let Some(ty) = ctx.active.ontology.object_types.get(object_type.as_str()) else {
        return error::wire(
            StatusCode::NOT_FOUND,
            "NOT_FOUND",
            &object_type,
            &request_id,
        );
    };
    let pk = match ty.properties.get(&ty.primary_key).map(|p| p.base_type) {
        Some(
            ontoforge_schema::ir::BaseType::String
            | ontoforge_schema::ir::BaseType::Date
            | ontoforge_schema::ir::BaseType::Timestamp,
        ) => Value::String(pk_text),
        _ => serde_json::from_str(&pk_text).unwrap_or(Value::String(pk_text)),
    };
    let Ok(object_type_name) = ObjectTypeName::try_from(object_type.clone()) else {
        return error::wire(
            StatusCode::NOT_FOUND,
            "NOT_FOUND",
            &object_type,
            &request_id,
        );
    };
    let engine = context::ScopedEngine {
        inner: &*host.engine,
        trace: &trace,
        limits,
        drift: &ctx.drift,
        purpose: context::EnginePurpose::Query,
    };
    let page = QueryService {
        principal: &ctx.principal,
        scope: &ctx.scope,
        active: Arc::clone(&ctx.active),
        engine: &engine,
        store: &host.store,
        limits: limits.execution,
        tokens: &host.tokens,
    }
    .execute_audited_observed(
        QueryRequest {
            set: ObjectSet::Pk {
                object_type: object_type_name.clone(),
                pk: pk.clone(),
            },
            select: ty.properties.keys().cloned().collect(),
        },
        |id| trace.reserved(id),
    )
    .await;
    let id = page.request_id.as_deref().unwrap_or(&request_id);
    let row = match page.result {
        Ok(page) if page.truncated => {
            return query_failure(
                &ontoforge_query::QueryError::CostExceeded,
                &trace,
                &object_type,
                id,
            );
        }
        Ok(page) => page.rows.into_iter().next(),
        Err(e) => return query_failure(&e, &trace, &object_type, id),
    };
    let Some(row) = row else {
        return error::wire(StatusCode::NOT_FOUND, "NOT_FOUND", &object_type, id);
    };
    let Some(type_scope) = ctx.scope.types.get(&object_type_name) else {
        return error::wire(StatusCode::NOT_FOUND, "NOT_FOUND", &object_type, id);
    };
    let Ok(pk_value) = PropertyValue::from_json(ty.properties.get(&ty.primary_key).unwrap(), &pk)
    else {
        return error::wire(StatusCode::NOT_FOUND, "NOT_FOUND", &object_type, id);
    };
    let current = row
        .properties
        .iter()
        .map(|(name, value)| (name.clone(), ontoforge_query::scope_scalar(value)))
        .collect::<BTreeMap<_, _>>();
    let request = HistoryRequest {
        type_name: &object_type_name,
        pk: &pk_value,
        scope: Some(type_scope),
        attrs: &ctx.principal.attrs,
        current_row: Some(&current),
        caller: CallerKind::Ordinary,
        limit,
        before_seq,
    };
    match crate::history_page::read_history_page(
        &host.store,
        request,
        &ctx.active,
        limits.execution.max_decoded_bytes,
    )
    .await
    {
        Ok(page) => error::response(StatusCode::OK, id, json!(page)),
        Err(e) => query_failure(&e, &trace, &object_type, id),
    }
}

pub(crate) fn history_entry(entry: ontoforge_storage::history::HistoryEntry) -> wire::HistoryEntry {
    wire::HistoryEntry {
        seq: entry.seq,
        event_id: entry.event_id,
        actor: entry.actor,
        action: entry.action,
        committed_at: entry.committed_at,
        op: entry.op.as_str().to_owned(),
        version: entry.version,
        values: entry
            .values
            .into_iter()
            .map(|(name, value)| (name.to_string(), value))
            .collect(),
        unset: entry
            .unset
            .into_iter()
            .map(|name| name.to_string())
            .collect(),
        masked_changes: entry
            .masked_changes
            .into_iter()
            .map(|name| name.to_string())
            .collect(),
        params: entry.params,
    }
}

fn action_limits() -> ActionLimits {
    ActionLimits::new(256, 256, 16 * 1024 * 1024).expect("static action limits")
}

fn action_response(
    result: Result<ActionOutcome, ontoforge_action::ActionError>,
    api_name: &str,
    request_id: &str,
) -> Response {
    match result {
        Ok(ActionOutcome::Committed(receipt)) => {
            error::response(StatusCode::OK, request_id, receipt_json(&receipt))
        }
        Ok(ActionOutcome::Validated) => {
            error::response(StatusCode::OK, request_id, json!({"validated": true}))
        }
        Err(error) => error::response(
            error::action_status(&error),
            request_id,
            json!(error::action_envelope(&error, api_name, request_id)),
        ),
    }
}

pub(crate) fn receipt_json(receipt: &ontoforge_action::ActionReceipt) -> Value {
    json!(wire::ActionReceipt {
        command_id: receipt.command_id.clone(),
        event_id: receipt.event_id.clone(),
        log_seq: receipt.log_seq,
        committed_at: receipt.committed_at.clone(),
        chosen_current_time: receipt.chosen_current_time.clone(),
        items: receipt
            .items
            .iter()
            .map(|item| wire::ItemReceipt {
                item_ordinal: u32::try_from(item.item_ordinal)
                    .expect("bounded action item ordinal"),
                edits: item
                    .edits
                    .iter()
                    .map(|edit| wire::EditSummary {
                        rule_ordinal: u32::try_from(edit.rule_ordinal)
                            .expect("bounded action rule ordinal"),
                        edit_ordinal: u32::try_from(edit.edit_ordinal)
                            .expect("bounded action edit ordinal"),
                        kind: edit.kind.clone(),
                        type_name: edit.type_name.clone(),
                        pk: edit.pk.clone(),
                        operation: edit.operation.clone(),
                        version_after: edit.version_after,
                    })
                    .collect(),
            })
            .collect(),
    })
}

fn url_query(query: Option<&str>) -> BTreeMap<String, String> {
    query
        .unwrap_or_default()
        .split('&')
        .filter_map(|part| part.split_once('='))
        .map(|(k, v)| (k.to_owned(), v.to_owned()))
        .collect()
}

async fn body_context<E: Engine + Send + Sync + 'static>(
    host: &ServerHost<E>,
    headers: axum::http::HeaderMap,
    body: Body,
    api_name: &str,
    limits: ServerLimits,
) -> Result<(crate::context::RequestContext, String, Vec<u8>), Response> {
    body_context_intent(
        host,
        headers,
        body,
        api_name,
        limits,
        context::MutationIntent::Read,
    )
    .await
}

/// Mutation-intent counterpart of [`body_context`], split out so the proof
/// gate composes its verdict — including the missing-proof/missing-policy
/// `403 CSRF_MISMATCH` — strictly BEFORE the body is read, size-checked or
/// parsed. The action route uses this for its whole surface: `validateOnly`
/// is a mutation intent the gate must classify before any body exists.
async fn body_context_mutation<E: Engine + Send + Sync + 'static>(
    host: &ServerHost<E>,
    headers: axum::http::HeaderMap,
    body: Body,
    api_name: &str,
    limits: ServerLimits,
) -> Result<(crate::context::RequestContext, String, Vec<u8>), Response> {
    body_context_intent(
        host,
        headers,
        body,
        api_name,
        limits,
        context::MutationIntent::Mutation,
    )
    .await
}

async fn body_context_intent<E: Engine + Send + Sync + 'static>(
    host: &ServerHost<E>,
    headers: axum::http::HeaderMap,
    body: Body,
    api_name: &str,
    limits: ServerLimits,
    intent: context::MutationIntent,
) -> Result<(crate::context::RequestContext, String, Vec<u8>), Response> {
    let (ctx, request_id) =
        context::context_from_headers_intent(host, headers, api_name, intent).await?;
    let body = to_bytes(body, limits.max_body_bytes)
        .await
        .map_err(|_| {
            error::wire(
                StatusCode::PAYLOAD_TOO_LARGE,
                "BODY_TOO_LARGE",
                api_name,
                &request_id,
            )
        })?
        .to_vec();
    Ok((ctx, request_id, body))
}

fn query_failure(
    error: &ontoforge_query::QueryError,
    trace: &context::RequestTrace,
    api_name: &str,
    id: &str,
) -> Response {
    if matches!(error, ontoforge_query::QueryError::Source)
        && let Some(response) = trace.source_failure(api_name, id)
    {
        return response;
    }
    error::wire(error::query_status(error), error.code(), api_name, id)
}

pub(crate) fn convert_set(input: wire::ObjectSet) -> Result<ObjectSet, ()> {
    Ok(match input {
        wire::ObjectSet::Pk { object_type, pk } => ObjectSet::Pk {
            object_type: ObjectTypeName::try_from(object_type).map_err(|_| ())?,
            pk,
        },
        wire::ObjectSet::Type { object_type } => ObjectSet::Type {
            object_type: ObjectTypeName::try_from(object_type).map_err(|_| ())?,
        },
        wire::ObjectSet::Where {
            object_type,
            predicate,
        } => ObjectSet::Where {
            object_type: ObjectTypeName::try_from(object_type).map_err(|_| ())?,
            predicate: convert_where(predicate)?,
        },
        wire::ObjectSet::Search {
            object_type,
            property,
            query,
            mode,
        } => ObjectSet::Search {
            object_type: ObjectTypeName::try_from(object_type).map_err(|_| ())?,
            property: PropertyName::try_from(property).map_err(|_| ())?,
            query,
            mode: match mode {
                wire::TermMode::Any => ast::TermMode::Any,
                wire::TermMode::All => ast::TermMode::All,
            },
        },
        wire::ObjectSet::Union { object_type, sets } => ObjectSet::Union {
            object_type: ObjectTypeName::try_from(object_type).map_err(|_| ())?,
            sets: sets
                .into_iter()
                .map(convert_set)
                .collect::<Result<_, _>>()?,
        },
        wire::ObjectSet::Intersect { object_type, sets } => ObjectSet::Intersect {
            object_type: ObjectTypeName::try_from(object_type).map_err(|_| ())?,
            sets: sets
                .into_iter()
                .map(convert_set)
                .collect::<Result<_, _>>()?,
        },
        wire::ObjectSet::Subtract {
            object_type,
            left,
            right,
        } => ObjectSet::Subtract {
            object_type: ObjectTypeName::try_from(object_type).map_err(|_| ())?,
            left: Box::new(convert_set(*left)?),
            right: Box::new(convert_set(*right)?),
        },
        wire::ObjectSet::SearchAround {
            object_type,
            base,
            link,
            direction,
        } => ObjectSet::SearchAround {
            object_type: ObjectTypeName::try_from(object_type).map_err(|_| ())?,
            base: Box::new(convert_set(*base)?),
            link: ontoforge_schema::ir::LinkTypeName::try_from(link).map_err(|_| ())?,
            direction: match direction {
                wire::LinkDirection::FromTo => ast::LinkDirection::FromTo,
                wire::LinkDirection::ToFrom => ast::LinkDirection::ToFrom,
            },
        },
    })
}

fn convert_where(input: wire::WhereClause) -> Result<ast::WhereClause, ()> {
    use ast::WhereClause as A;
    use wire::WhereClause as W;
    let prop = |value: String| PropertyName::try_from(value).map_err(|_| ());
    Ok(match input {
        W::Eq { property, value } => A::Eq {
            property: prop(property)?,
            value: ast::QueryLiteral(value),
        },
        W::Gt { property, value } => A::Gt {
            property: prop(property)?,
            value: ast::QueryLiteral(value),
        },
        W::Gte { property, value } => A::Gte {
            property: prop(property)?,
            value: ast::QueryLiteral(value),
        },
        W::Lt { property, value } => A::Lt {
            property: prop(property)?,
            value: ast::QueryLiteral(value),
        },
        W::Lte { property, value } => A::Lte {
            property: prop(property)?,
            value: ast::QueryLiteral(value),
        },
        W::IsNull { property } => A::IsNull {
            property: prop(property)?,
        },
        W::In { property, values } => A::In {
            property: prop(property)?,
            values: values.into_iter().map(ast::QueryLiteral).collect(),
        },
        W::StartsWith { property, value } => A::StartsWith {
            property: prop(property)?,
            value,
        },
        W::ContainsAnyTerm { property, value } => A::ContainsAnyTerm {
            property: prop(property)?,
            value,
        },
        W::ContainsAllTerms { property, value } => A::ContainsAllTerms {
            property: prop(property)?,
            value,
        },
        W::And { clauses } => A::And {
            clauses: clauses
                .into_iter()
                .map(convert_where)
                .collect::<Result<_, _>>()?,
        },
        W::Or { clauses } => A::Or {
            clauses: clauses
                .into_iter()
                .map(convert_where)
                .collect::<Result<_, _>>()?,
        },
        W::Not { clause } => A::Not {
            clause: Box::new(convert_where(*clause)?),
        },
    })
}

pub(crate) fn convert_order(input: wire::OrderBy) -> Result<ast::OrderBy, ()> {
    Ok(ast::OrderBy {
        property: PropertyName::try_from(input.property).map_err(|_| ())?,
        direction: match input.direction {
            wire::Direction::Asc => ast::Direction::Asc,
            wire::Direction::Desc => ast::Direction::Desc,
        },
        nulls: match input.nulls {
            wire::Nulls::First => ast::Nulls::First,
            wire::Nulls::Last => ast::Nulls::Last,
        },
    })
}
pub(crate) fn convert_measure(input: wire::AggregateMeasure) -> Result<ast::AggregateMeasure, ()> {
    Ok(match input {
        wire::AggregateMeasure::Count { property } => ast::AggregateMeasure::Count {
            property: property
                .map(PropertyName::try_from)
                .transpose()
                .map_err(|_| ())?,
        },
        wire::AggregateMeasure::Sum { property } => ast::AggregateMeasure::Sum {
            property: PropertyName::try_from(property).map_err(|_| ())?,
        },
        wire::AggregateMeasure::Avg { property } => ast::AggregateMeasure::Avg {
            property: PropertyName::try_from(property).map_err(|_| ())?,
        },
        wire::AggregateMeasure::Min { property } => ast::AggregateMeasure::Min {
            property: PropertyName::try_from(property).map_err(|_| ())?,
        },
        wire::AggregateMeasure::Max { property } => ast::AggregateMeasure::Max {
            property: PropertyName::try_from(property).map_err(|_| ())?,
        },
        wire::AggregateMeasure::Distinct { property } => ast::AggregateMeasure::Distinct {
            property: PropertyName::try_from(property).map_err(|_| ())?,
        },
    })
}
