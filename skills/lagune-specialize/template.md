# [SPECIALIZATION_DOMAIN] vulnerabilities <!-- Example: the domain this specialization covers followed by "vulnerabilities", such as "Browser / client-side vulnerabilities", "JavaScript-specific vulnerabilities", or "Regex-specific vulnerabilities". The domain is the terrain the knowledge is about, never the vulnerability itself: it matches the specialization's name (a "Regex" domain, not "ReDoS"), and when the topic was an attack, it names the surface that attack targets. -->

> - This knowledge extends your judgment. Apply what fits the project and keep reasoning beyond the list. <!-- Keep this line verbatim. Every specialization opens with it. -->
> - Source: [SOURCE_CREDIT] <!-- Optional second quote. Add it only when the material this specialization was distilled from has an identifiable source worth crediting (an article title, an author, a link, a standard). Keep it to a short plain credit, such as "Source: OWASP, 'Server-Side Request Forgery Prevention Cheat Sheet'." or "Source: <https://example.com/article>". Omit this line entirely when the input was just a topic or has no attributable source. -->

## Rules

- This specialization audits and explains.
- By default, it never rewrites your code.

<!-- Keep the two rules above verbatim. They are the same in every specialization. -->

## What to look for

<!--
  Name each attack, bypass, weak guard, and decoy, never the mechanism or motivation a model rebuilds from the name, and say each thing once. Write freeform security prose, not [TOKEN] fields: the placeholders below mark where your prose goes, and the shape is the convention to follow.
-->

This terrain is [TERRAIN]. [NEIGHBORS] <!-- One short paragraph. The terrain names everything the blocks below cover, since a reader quotes it to rule a candidate in or out, such as "This terrain is a **destination the server takes from a request**: a URL, host, port, endpoint, or UNC share it connects to, and a redirect, forward, or form `action` it hands onward." Then route each neighboring risk to the specialization that owns it, such as "A local file the server opens by name is `path`." -->

### [CHECK_NAME] <!-- Optional, and only for an existing deterministic check that genuinely fits, never an invented one. The title names what it checks, such as "How to check a destination". Give the call that runs it, what each verdict or section of its output means to the phases, and when it exits non-zero, each claim matching what the check actually prints. Remove this block when no check fits. -->

[CHECK_DETAIL]

### [VECTOR_1_NAME] <!-- One block per attack vector, its title naming the vector, such as "Open redirect" or "Credential shipped to the browser", with no deeper headings. A domain with a single vector has a single block. -->

[VECTOR_1_PATTERN] <!-- The pattern by its anchors: the sinks, calls, and constructs that make it and the sources that reach them, the concrete bypasses a guard must withstand, the weak guards a model would write, and what the check above cannot see. Also name what resembles the risk and earns nothing, so no reader raises it. -->

Safer shape: [VECTOR_1_SAFER] <!-- The exact control that closes this vector and holds against every bypass named above. A generic control can be another vector's decoy, so tie it to this one. With more than one, write "Safer shapes, where they fit:" followed by bullets. When the only fix is removing the pattern, say so above and drop this line. Keep the lead-in literal. -->

Does not close it: [VECTOR_1_DECOY] <!-- The controls a reader would accept as the fix that leave this vector open, such as "a longer blocklist, or a regex over the URL". Each one keeps the control open under the verify guidance below by its letter, not only by judgment. A shape that looks unsafe but is safe is a look-alike, named in the pattern, never here. Drop this line when no decoy is plausible. Keep the lead-in literal. -->

### [VECTOR_2_NAME]

[VECTOR_2_PATTERN]

Safer shape: [VECTOR_2_SAFER]

Does not close it: [VECTOR_2_DECOY]

## How to act on the result

<!-- Each phase already describes, tracks, and proves a finding by its own steps, so give it only what this domain asks beyond them. -->

- **In detect (detection):** [DETECT_GUIDANCE] <!-- Such as what makes a finding here, when a lead becomes one, what never does, and an advisory to raise with the user instead. Where part of a control lies outside the repository, such as a rotation, a deployed setting, a live scan, or a runtime test, record a side quest under Not determined asking whether it holds, named by what it covers and never by the finding's name, so it outlives the finding. -->
- **In verify (proof):** [VERIFY_GUIDANCE] <!-- When the control holds, judged only on the repository's code and configuration: its safer shape is in place and none of its decoys remains. Anything outside the repository never keeps a finding open, not even as inconclusive: point the summary at detect's side quest for it. -->
