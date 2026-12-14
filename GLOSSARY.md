# ontoforge

Vocabulary for the ontology service's identity and authorization model. Domain
terms only — no implementation, schema, or storage detail.

## Language

**Principal**:
An authenticated caller, identified as `{issuer}|{subject}`. Carries external
group names and typed attributes from the identity provider.
_Avoid_: user account, login

**Role**:
A named bundle of business permissions (object/property scopes, actions, SQL
levels) and — pending integration — management permissions, granted to subjects.
_Avoid_: profile, policy

**RoleBinding**:
The association of a Role to one or more subjects (users or groups).
_Avoid_: assignment, grant record

**Membership**:
The relation recording that a Principal belongs to a LocalGroup.
_Avoid_: subscription, enrollment

**LocalGroup**:
A group created and administered inside ontoforge, with a stable internal
identity independent of its display name. Membership is stored locally.
_Avoid_: team, org

**ExternalGroup**:
A group asserted by the external identity provider inside verified tokens.
Read-only inside ontoforge; never merged with a LocalGroup by name.
_Avoid_: imported group, synced group

**Permission**:
An authorization to perform an operation — business or management.
_Avoid_: right, privilege flag

**ServicePrincipal**:
A non-human authenticated caller with independently assigned roles; never an
implicit administrator.
_Avoid_: service account, bot user, API key

**DelegatedGrant**:
A recorded permission for a client to act on a user's behalf within an approved
scope that never exceeds the user's current effective rights.
_Avoid_: impersonation, token handoff

**SessionIdentityEvidence**:
Verified external identity information retained to reconstruct a browser
session's identity. It is not a grant of current permissions.
_Avoid_: saved permissions, cached authorization

**SessionEligibility**:
Whether a browser session may currently be considered for authentication.
Eligibility does not imply authorization or destruction of expired evidence.
_Avoid_: retention, permanent login

**SnapshotRetention**:
How long encrypted identity-evidence copies remain available for storage and
operational handling. It is distinct from the session's eligibility.
_Avoid_: session validity, physical erasure
