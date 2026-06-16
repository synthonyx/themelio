# Philosophy

Themelio exists for one claim: that compliance with EU regulation can be a
property a system has *by construction*, not a layer audited on afterwards. This
chapter is the *why* behind every rule you will meet. Read it once and the idioms
stop feeling arbitrary.

## Compliant by construction

Most software treats compliance as inspection: build the system, then check it
against the rules, then paper the gaps. The gaps are found late, the evidence is
reconstructed, and the next change reopens them.

Themelio inverts this. The primitives are shaped so that the compliant thing is
the *only* thing you can express. You cannot record an audit event without
recording how much to trust its clock, because time *is* a `TrustedInstant`
carrying its divergence from UTC. You cannot put a secret in a log in cleartext,
because secrets are `Secret<T: Zeroize>` and the redaction is on the type. The
audit chain is tamper-evident because each entry hashes the previous one — not
because a policy says to check. Compliance becomes a predicate over evidence the
system was already forced to record, rather than a report assembled after the
fact.

## Two tiers, one vocabulary

Themelio is a **spine** and a **hosted runtime**.

The spine (`themelio-foundation`, `-compliance`, `-primitives`) is the shared
*vocabulary* of compliance: identity, trusted time, secrets, personal-data
tagging, the audit chain, the regulatory taxonomy. It is `no_std`, synchronous,
dependency-free, and `forbid(unsafe_code)` — deliberately austere, because it is
consumed not only by web services but by an external OS kernel (Synthonyx EOS)
running under QEMU. Anything the spine imports, the kernel must tolerate.

The runtime tier is where the real world lives: async, `tokio`, storage
backends, HTTP adapters, sidecars — everything that does I/O or carries heavy
dependencies. The split is not app-versus-systems; it is *vocabulary* versus
*plumbing*. The same word — `TrustedInstant`, `AuditEntry` — means the same
thing in a Postgres-backed service and in a kernel, even though the plumbing
underneath could not be more different.

That a kernel and a web service independently needed the same vocabulary is the
evidence the abstraction is real, not invented.

## Primitives that profile over frameworks

The eight EU frameworks Themelio targets — GDPR, NIS2, DORA, eIDAS 2.0, PSD2
SCA, ISO/IEC 27001, MiFID II, ECSPR — overlap enormously. MiFID record-keeping
and DORA incident evidence both ride the audit chain and trusted time. PSD2 and
ECSPR investor checks both ride the same authentication primitives.
Classification serves GDPR and ISO 27001 alike.

So Themelio does **not** build eight parallel compliance hierarchies. It builds
a small set of mechanism-neutral primitives, and each framework *profiles over*
them: it states its specific obligation as a predicate over what the primitives
already record. "MiFID-reportable entries must carry a UTC divergence within the
applicable bound" is a profile over `Traceability`, not a new MiFID type.

This is why a framework-named type in the spine is forbidden. The moment you
write `MifidClock`, you have turned a reusable primitive into single-framework
policy, and policy belongs in the consuming product. The benefit is leverage:
get the primitive right once and every framework that profiles over it comes
along for less work, with the overlaps handled by sharing rather than
duplication.

## Open, on purpose

The library is dual-licensed **Apache-2.0 OR MIT** — the permissive Rust
standard — so the spine can be consumed by the GPL-3.0 EOS, by AGPL or
proprietary products, and by third parties without friction. The products built
*on* Themelio may be copyleft; the vocabulary they share must not be. The
dependency arrow points one way: products depend on Themelio, never the reverse.

This openness is also part of the compliance argument. A regulated organisation
can read exactly how the guarantees are made — there is no black box between the
claim and the mechanism. That auditability is a feature of the design, not a
disclosure forced by the license.

## What this asks of you

When you build on Themelio: reach for the primitive, not a workaround; express
your regulation as a predicate over recorded evidence; and resist the urge to
make the vocabulary know about your specific framework. When you contribute *to*
Themelio: keep the spine austere, promote to it only at the second real
consumer, and make every guarantee demonstrable — a test that asserts the
contract, a matrix row that maps it, a bound the system reports honestly. The
rest of the guide and the contributor docs are this philosophy made concrete.
