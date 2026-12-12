# Changelog

## [0.23.1](https://github.com/wellwelwel/lagune/compare/v0.23.0...v0.23.1) (2026-12-12)


### Bug Fixes

* **catalog:** resolve `secret` false positives ([b2b8b8c](https://github.com/wellwelwel/lagune/commit/b2b8b8c115cc5f80015a01c0a4ee9a158f2cc38a))
* **catalog:** stop calling a crypto key read from the environment exposed ([35761de](https://github.com/wellwelwel/lagune/commit/35761de74b1370815164e56b5cadf4c55e9b3675))
* **interpreter:** lead only real child_process imports and exec calls that may reach a shell ([24350ca](https://github.com/wellwelwel/lagune/commit/24350ca575da4e46c7cb2ab89e05a66dd14d58d9))

## [0.23.0](https://github.com/wellwelwel/lagune/compare/v0.22.0...v0.23.0) (2026-12-12)


### Features

* **catalog:** flag an OAuth client that redeems a code at the wrong provider ([a8c2793](https://github.com/wellwelwel/lagune/commit/a8c2793d8a96d2ffc5be80a3fa8bdd39f0a70d6d))
* **catalog:** organize the access-control specialization by attack vector ([a5d944b](https://github.com/wellwelwel/lagune/commit/a5d944bbc9cac409aad13329453b79f9234ad31b))
* **catalog:** organize the browser specialization by attack vector ([916c163](https://github.com/wellwelwel/lagune/commit/916c163a0b864e37aa9e34414aac00c46888dc74))
* **catalog:** organize the crypto specialization by attack vector ([a0df1e3](https://github.com/wellwelwel/lagune/commit/a0df1e3e1494c6b532c35942be558f745babe7d7))
* **catalog:** organize the http-request specialization by attack vector ([9d6e320](https://github.com/wellwelwel/lagune/commit/9d6e3204fa2542c9226433e85cf6e8cbdeb5a702))
* **catalog:** organize the infra specialization by attack vector and flag self-hosted runners serving fork pull requests ([a1ab35c](https://github.com/wellwelwel/lagune/commit/a1ab35ca60e2fffc2139c2aa40cc20c33e937f1a))
* **catalog:** organize the path specialization by attack vector ([5059319](https://github.com/wellwelwel/lagune/commit/5059319ff0a7ec8c6a1a891fc1738d3643100921))
* **catalog:** organize the regex specialization by attack vector and flag validators a crafted value slips past ([e5c4a92](https://github.com/wellwelwel/lagune/commit/e5c4a9232583e9f4a506c44f1042cfc09e3859fe))
* **catalog:** organize the sql specialization by attack vector ([0e41d2a](https://github.com/wellwelwel/lagune/commit/0e41d2a45adaca2fb0c58c7a9c30f665d034f761))


### Bug Fixes

* **agent:** flag only real agent SDK calls and read a cap at the level the SDK reads it ([15805f3](https://github.com/wellwelwel/lagune/commit/15805f3ba1696fd96daad90f4e4ab75b0a3a5336))
* **catalog:** route a Terraform or Dockerfile secret to the infra check by its real name ([1ad0ac6](https://github.com/wellwelwel/lagune/commit/1ad0ac624563b395fe8fac365bd9c97c2efc771f))
* **cors:** flag an origin regex that leaves the host open at the end or has an unescaped dot ([d7b0157](https://github.com/wellwelwel/lagune/commit/d7b0157fb0d44531fbe193e365150e5eabfaed6a))
* **cors:** review only origin patterns a call can match partially, and catch a dot left unescaped after a group ([4672545](https://github.com/wellwelwel/lagune/commit/4672545bd840e839f72bc3317d8358cf3b7e0fd8))
* **crypto:** flag RSA with no padding and lead RSA encryption with PKCS[#1](https://github.com/wellwelwel/lagune/issues/1) v1.5 padding ([c4ee0cd](https://github.com/wellwelwel/lagune/commit/c4ee0cdf911b7494f9de2ed196911644523e81af))
* **crypto:** flag textbook RSA only at an RSA call and read a compared name in any order or case ([cc1ae0a](https://github.com/wellwelwel/lagune/commit/cc1ae0a7799e4a3e73231d5304e5dba04220aff3))
* **crypto:** lead a variable-time comparison of a MAC or signature held in a compound name ([a0664a6](https://github.com/wellwelwel/lagune/commit/a0664a6f702c2d0e5f0f2faa625796613481f9fb))
* **crypto:** lead a variable-time signature comparison and skip one against a literal ([1662d6d](https://github.com/wellwelwel/lagune/commit/1662d6dec71f86c4504ce7e571e3572d4f942674))
* **crypto:** name the default RSA padding only in the Java and Kotlin lead ([94d377d](https://github.com/wellwelwel/lagune/commit/94d377d0c97727a9caa611746abcc2c117aebaf8))
* **crypto:** read security words inside camelCase and snake_case names ([bc512c5](https://github.com/wellwelwel/lagune/commit/bc512c515094ff5eb32b90c5893cf4e47ca088c1))
* **crypto:** treat a Java or Kotlin cipher named with no mode as ECB ([481ef3c](https://github.com/wellwelwel/lagune/commit/481ef3c4a47233dc9ab287204ee9ecf93b3d7b46))
* **dashboard:** trim trailing separators from the served root in linear time ([123e669](https://github.com/wellwelwel/lagune/commit/123e669e08c0d02692412090665e5fdc371cd5e0))
* **infra:** flag a Dockerfile ARG or ENV that bakes a literal secret into the image ([a6c7458](https://github.com/wellwelwel/lagune/commit/a6c745843b7496fe9ebadd41a45243aaa1f4726e))
* **infra:** flag a download run in a shell through a path, a tee, or a command substitution ([f2d9812](https://github.com/wellwelwel/lagune/commit/f2d9812c2c8a4c22e5e238df46b7ed26b804648b))
* **infra:** flag a literal secret held as a secret-named variable default ([4aa1c85](https://github.com/wellwelwel/lagune/commit/4aa1c85acbd4e078e58e45136356f6c22cc4adc6))
* **infra:** flag a public database or a public-write bucket ACL and advise on a public-read one ([518a76d](https://github.com/wellwelwel/lagune/commit/518a76d495f1ca5fc2f277b8e094beecf8a58c09))
* **infra:** flag encryption disabled under any Terraform encryption attribute ([c7fdf9e](https://github.com/wellwelwel/lagune/commit/c7fdf9ed7e44e22fb5c6637075f0af0e6f01c253))
* **infra:** flag script injection through github.head_ref or a github-script body ([44ebe71](https://github.com/wellwelwel/lagune/commit/44ebe71f47d2f1ef2b4997c922d73e8c5afa7eba))
* **infra:** judge each command alone so a check of another file never clears a piped download ([0544b56](https://github.com/wellwelwel/lagune/commit/0544b568abf70cc7cf6055239c0a2dcf53493595))
* **infra:** read a standalone security group ingress rule resource ([004f468](https://github.com/wellwelwel/lagune/commit/004f468ee00658b99f962352b4b18f00e83092cf))
* **infra:** read wildcards in jsonencode and Principal objects and judge each IAM statement by its own effect ([3ee5de6](https://github.com/wellwelwel/lagune/commit/3ee5de661336e5401b4c33d76a150dc7927a52f3))
* **infra:** reserve failures for proven risks and review what the files cannot prove ([89c69ac](https://github.com/wellwelwel/lagune/commit/89c69ac4cd44899e1f5cc74e6411eefa84e6574d))
* **infra:** treat an Allow statement with NotAction, NotResource, or NotPrincipal as an IAM wildcard ([bd6c171](https://github.com/wellwelwel/lagune/commit/bd6c1717b69df2ed926948550f5da69fd4ae743b))
* **interpreter:** judge a YAML load by its own loader argument and call shell: true a shell ([95f100f](https://github.com/wellwelwel/lagune/commit/95f100ff7bae2f3d846aa2b916f127d40d2cb4f0))
* **jwt:** fail on an algorithm the token chooses, never on one its key declares ([137bb17](https://github.com/wellwelwel/lagune/commit/137bb17a0da4e7f28949fc21633cd03f5214bb2b))
* **regex:** judge each pattern by the engine that actually runs it ([c1dd6e6](https://github.com/wellwelwel/lagune/commit/c1dd6e60497f6fc2cf54d3a71986ff584fdb803f))
* **regex:** judge each pattern with the flags its call or literal sets and leave a NonBacktracking regex alone ([c2f6aeb](https://github.com/wellwelwel/lagune/commit/c2f6aeb893410f885e54abae78711e44068510b9))
* **regex:** leave a literal passed straight into a NonBacktracking regex alone on every path ([dff5da4](https://github.com/wellwelwel/lagune/commit/dff5da4ccc1666f68443d396c5fcf18db3bc351b))
* **regex:** never fail a pattern that Go's regexp or Rust's regex runs ([4f9d25a](https://github.com/wellwelwel/lagune/commit/4f9d25a2028cd7f0d8ad1aab5463d5dceb101668))
* **regex:** read a JavaScript regex literal whose character class holds a slash ([5a5cfcc](https://github.com/wellwelwel/lagune/commit/5a5cfcc122dd2f93b3e7d41a630e0bc1a4fae497))
* **regex:** read a pattern spelled with a Python named group or a leading inline flag ([62a4f43](https://github.com/wellwelwel/lagune/commit/62a4f43bd0a4679371b4e44f3d076766ba60327f))
* **regex:** read an Elixir sigil's interpolation only up to the next sigil, in linear time ([d214343](https://github.com/wellwelwel/lagune/commit/d214343d747fd8c0d195f037b92c0f3e14e28a9f))
* **skills:** show tag examples the built-in catalog actually carries ([31e7db3](https://github.com/wellwelwel/lagune/commit/31e7db3af4fb56cf651b611e29874dba79080b22))


### Performance Improvements

* **infra:** read Dockerfile ARG and ENV lines with linear patterns ([daf9e63](https://github.com/wellwelwel/lagune/commit/daf9e63b8af5592268a1c98286ef95d822492917))
* **infra:** read github.head_ref and secret-named variables with linear patterns ([42d43ef](https://github.com/wellwelwel/lagune/commit/42d43efb024e6f18c534f74adf9f05daf13f52f4))

## [0.22.0](https://github.com/wellwelwel/lagune/compare/v0.21.0...v0.22.0) (2026-12-10)


### Features

* **catalog:** organize the dependency specialization by attack vector ([104756e](https://github.com/wellwelwel/lagune/commit/104756e56a2bad586e7415691d5a11651ff5701b))
* **catalog:** organize the federation specialization by attack vector ([dee59be](https://github.com/wellwelwel/lagune/commit/dee59bedabf0ad404875fb7eb3efcda29b5f4409))
* **catalog:** organize the interpreter specialization by attack vector ([205a1dd](https://github.com/wellwelwel/lagune/commit/205a1dd447629cfdcbbff106d200d71e0a91b86d))
* **catalog:** organize the llm specialization by attack vector ([3fe51a7](https://github.com/wellwelwel/lagune/commit/3fe51a7ff6e0df23bf0280724785947963b18972))
* **specialize:** organize new specializations by attack vector ([36016ed](https://github.com/wellwelwel/lagune/commit/36016edf53ca8046384cb471623d7d2667889db5))


### Bug Fixes

* **agent:** read caps set through variables and flag uncapped Python agent SDK calls ([878211f](https://github.com/wellwelwel/lagune/commit/878211fb13b115ef0f4418d91244b6b8cd2d9ff3))
* **interpreter:** recognize a safe YAML loader passed after a nested call ([1d307a8](https://github.com/wellwelwel/lagune/commit/1d307a8dbbaffc891d1374688559e5c86870d98b))
* **interpreter:** stop flagging safe YAML loaders and stop calling every child_process import a shell ([5266baf](https://github.com/wellwelwel/lagune/commit/5266bafb305e601da6c381de950541048b2083d7))
* **jwt:** fail only on unsafe verification and read pins declared away from the call ([0ab9598](https://github.com/wellwelwel/lagune/commit/0ab95982726b6d255b281ba3483d6c6016efe919))
* **jwt:** resolve Python allowlists held in a name and state the release rule a lead depends on ([59835f0](https://github.com/wellwelwel/lagune/commit/59835f05203c5d1850ccd8079dc9aae3a7e380f6))
* **jwt:** treat an algorithms allowlist read from the token itself as unsafe ([757bbf7](https://github.com/wellwelwel/lagune/commit/757bbf7628175d2a99be2e72ca12e2250b899502))

## [0.21.0](https://github.com/wellwelwel/lagune/compare/v0.20.0...v0.21.0) (2026-11-18)


### Features

* **catalog:** organize the network specialization by attack vector ([fb74d9b](https://github.com/wellwelwel/lagune/commit/fb74d9bce11373e3b8a98e49910fa6470eda4d3e))
* **catalog:** organize the secrets specialization by attack vector ([d115c0e](https://github.com/wellwelwel/lagune/commit/d115c0e2ef4fbf141b53e9f615a5ae429ae1b5e5))
* distribute Lagune as a Claude organization plugin ([bb645e4](https://github.com/wellwelwel/lagune/commit/bb645e437306a0de70203dc52ed41510e71c991d))
* **secrets:** lead real-looking values in environment templates to a manual check ([d698e95](https://github.com/wellwelwel/lagune/commit/d698e9549aae5086774d34365575a0924173a4fd))
* **secrets:** scan Git history for committed secrets ([05338a3](https://github.com/wellwelwel/lagune/commit/05338a333bcffe9dcabfa233e0b29605628faf53))


### Bug Fixes

* **hooks:** fail only on strings the code proves are RegExp ([df8fbb6](https://github.com/wellwelwel/lagune/commit/df8fbb6c27e9ccd426132f755de7ebe458c64a05))
* **network:** flag a hostless file URL as a private target ([a2323b8](https://github.com/wellwelwel/lagune/commit/a2323b86b56e206a145bc08a2a14f7487197947c))
* **skills:** let a specialization's reading keep a risk open where its checker is silent ([3d8916d](https://github.com/wellwelwel/lagune/commit/3d8916dd449858193d0c6e7a5eb913d97aee4929))

## [0.20.0](https://github.com/wellwelwel/lagune/compare/v0.19.0...v0.20.0) (2026-11-15)


### Features

* **catalog:** tailor a specialization read to the phase asking for it ([6004d59](https://github.com/wellwelwel/lagune/commit/6004d59c805baf356e058e3a23e50f0072c5fa6e))

## [0.19.0](https://github.com/wellwelwel/lagune/compare/v0.18.2...v0.19.0) (2026-11-14)


### Features

* add hook and specialization in `dependency` defense ([d1f2238](https://github.com/wellwelwel/lagune/commit/d1f22381f31eeedfa0804b006a7333be7c59f267))
* **detect:** suggest keeping open findings out of a public repository ([252322d](https://github.com/wellwelwel/lagune/commit/252322d8b2cd6b0e2404b6536e04dc5103c185a3))
* improve false positive precision ([0ec9585](https://github.com/wellwelwel/lagune/commit/0ec9585af3e70c15a1dc76a5b4651651b7c7285e))
* **secrets:** report environment files Git tracks ([1a1bf78](https://github.com/wellwelwel/lagune/commit/1a1bf7803e7c6ef438e30ed064712da46a545250))
* **secrets:** report sensitive files under version control ([0545ee5](https://github.com/wellwelwel/lagune/commit/0545ee53731fad23a6a179bc15f68a5e7366faf6))
* **secrets:** warn about sensitive files Git would commit ([3d49cee](https://github.com/wellwelwel/lagune/commit/3d49cee57f7a32ac1e9a3178e402a826ecb06d2c))


### Bug Fixes

* **dependency:** fail only on risks the project's files prove ([99f3034](https://github.com/wellwelwel/lagune/commit/99f3034cedc9dacdbb1bb100a4e36824b70a31af))

## [0.18.2](https://github.com/wellwelwel/lagune/compare/v0.18.1...v0.18.2) (2026-11-12)


### Bug Fixes

* close a secret finding once the code no longer holds it ([7f1cf16](https://github.com/wellwelwel/lagune/commit/7f1cf163832af6e04efadc380e8280e10f435b0a))
* **credential-endpoint:** close guessing findings on the limits the code enforces ([c960e33](https://github.com/wellwelwel/lagune/commit/c960e33dc112254471f31bdf35d9107c9d2ef8be))
* **engine:** keep every finding and setting when phases write at once ([83ec193](https://github.com/wellwelwel/lagune/commit/83ec193b19ee43c6d12136b6252353a342e18c20))
* **llm:** close AI findings on the controls the code enforces ([cbee34b](https://github.com/wellwelwel/lagune/commit/cbee34b3d9087991bdbd19c9fafa0fc428e0f2ef))
* **specialize:** keep verify guidance to what the code can show ([c2e63ba](https://github.com/wellwelwel/lagune/commit/c2e63baff96c799d543fb5500fd5bb3309bb00d9))
* **supabase:** close RLS findings on what the policies and code show ([70c073d](https://github.com/wellwelwel/lagune/commit/70c073dc2ff7cd51116fdae0c148ddbb067806fb))
* **transport:** close TLS findings on what the repository configures ([d3aa896](https://github.com/wellwelwel/lagune/commit/d3aa89618ffb7f7388894380bdf57f0bc51ead12))

## [0.18.1](https://github.com/wellwelwel/lagune/compare/v0.18.0...v0.18.1) (2026-11-07)


### Bug Fixes

* **plugins:** detect the project from Claude Code's session ([2f56e66](https://github.com/wellwelwel/lagune/commit/2f56e66cefd496424594e6d6b1d13d2ceb47be0a))

## [0.18.0](https://github.com/wellwelwel/lagune/compare/v0.17.0...v0.18.0) (2026-11-05)


### Features

* bring hook configs to the Dashboard ([299dc21](https://github.com/wellwelwel/lagune/commit/299dc2185aac66f71b3c9fe39975d6350695e2c1))

## [0.17.0](https://github.com/wellwelwel/lagune/compare/v0.16.0...v0.17.0) (2026-11-04)


### Features

* **charter:** suggest an agent instruction that builds with /lagune by default ([cb5100a](https://github.com/wellwelwel/lagune/commit/cb5100a88fd25e48b0697f7156f19974862229c5))
* **hooks:** support for custom scopes ([9d85a58](https://github.com/wellwelwel/lagune/commit/9d85a58c46458751223f38e0590314fadf16bc3f))
* **lagune:** steer models to invoke the skill before building ([58f0b5a](https://github.com/wellwelwel/lagune/commit/58f0b5aa3e6ac24d128ec0e720d68230122382ff))


### Bug Fixes

* **engine:** harden the hooks against crafted input and runtime tampering ([803df8c](https://github.com/wellwelwel/lagune/commit/803df8c73b0a960f5e843740552368bb65e7b590))
* **engine:** stop stalled hooks at a deadline and ignore inherited keys ([71cf1b5](https://github.com/wellwelwel/lagune/commit/71cf1b5986b7386017c936b1e5ff9511cb3f33c8))
* **hooks:** leave out what Git ignores from default scans ([a773f1f](https://github.com/wellwelwel/lagune/commit/a773f1f542287115acc6cdb510bab1b95a7961ce))

## [0.16.0](https://github.com/wellwelwel/lagune/compare/v0.15.0...v0.16.0) (2026-11-03)


### Features

* **configs:** publish JSON schema ([067c1e9](https://github.com/wellwelwel/lagune/commit/067c1e9e34270f923a9c7bf3b1e653473678a4fb))
* distribute Lagune as a Claude Code plugin ([925b038](https://github.com/wellwelwel/lagune/commit/925b0384aaff5d5b3f7621d96ce739c64cf5f946))
* distribute Lagune as a Codex plugin ([e770cb6](https://github.com/wellwelwel/lagune/commit/e770cb63936dd818ed73a6f460edfef867ca6ef8))
* distribute Lagune as a Cursor plugin ([e3788df](https://github.com/wellwelwel/lagune/commit/e3788df3109fada6ef51f509da1f75f6f7647e56))
* distribute Lagune as a Devin CLI plugin ([ff653ea](https://github.com/wellwelwel/lagune/commit/ff653ea51b3fad0d696ebbb86bfb7dba5cc8bc7f))
* distribute Lagune as a Factory Droid plugin ([46d3ac1](https://github.com/wellwelwel/lagune/commit/46d3ac1753482b50baff6921958568f02cc705ee))
* distribute Lagune as a Gemini CLI extension ([5058bea](https://github.com/wellwelwel/lagune/commit/5058bea75ac8600f71945d771678ebde3620886d))
* distribute Lagune as a GitHub Copilot CLI plugin ([0ca1bda](https://github.com/wellwelwel/lagune/commit/0ca1bda453fb83f46ac3d8ab253117c057b18630))
* distribute Lagune as a Grok Build plugin ([4530f6b](https://github.com/wellwelwel/lagune/commit/4530f6b2250ae5725557f1861d0e8f75dd75661a))
* distribute Lagune as a Hermes Agent plugin ([9f9a302](https://github.com/wellwelwel/lagune/commit/9f9a30285a7d1206b4e504ecd83cb4a176d70a97))
* distribute Lagune as a Kimi Code plugin ([a9af124](https://github.com/wellwelwel/lagune/commit/a9af124830beb0037d8bbaeacfedaef27cb24f9a))
* distribute Lagune as a Muse Code plugin ([1c6a549](https://github.com/wellwelwel/lagune/commit/1c6a54994ad23f42fa49fb6640f688fc9e528520))
* distribute Lagune as a Pi package ([2adac25](https://github.com/wellwelwel/lagune/commit/2adac25f665279d97c6307ec68b1fb9a9ce38a2b))
* distribute Lagune as a Qwen Code extension ([66d1fb0](https://github.com/wellwelwel/lagune/commit/66d1fb0c47aca1ee94446753bdbd9a86c66515a1))
* distribute Lagune as an Antigravity CLI plugin ([ad97efb](https://github.com/wellwelwel/lagune/commit/ad97efb261589a4fb2c32f62426c358b3c0bc92b))
* distribute Lagune as an OpenCode plugin ([ec89815](https://github.com/wellwelwel/lagune/commit/ec89815ca7a56bdb2f14e4dcf6756443f2354ebd))
* distribute Lagune through `skills.sh` ([#23](https://github.com/wellwelwel/lagune/issues/23)) ([262b355](https://github.com/wellwelwel/lagune/commit/262b3557e76c51d2ac5f23991f0244921ceb5691))
* run engine as an MCP server ([35c92c8](https://github.com/wellwelwel/lagune/commit/35c92c8b60450aed2407b7cce1b2071d2888dce0))


### Bug Fixes

* use `-` instead of `.` in command names ([955e4ae](https://github.com/wellwelwel/lagune/commit/955e4ae89c49359e8bfe9389a73a102b29c43b80))

## [0.15.0](https://github.com/wellwelwel/lagune/compare/v0.14.0...v0.15.0) (2026-10-04)


### Features

* add deterministic `cvss` hook ([d4e3cdf](https://github.com/wellwelwel/lagune/commit/d4e3cdf32510c9b4cb8780d6e71a34898cb8fd5c))
* add support to Devin Desktop agent ([eb297c8](https://github.com/wellwelwel/lagune/commit/eb297c84e484c9c6db516252175e71062b6e3972))
* add support to ForgeCode agent ([2e40b83](https://github.com/wellwelwel/lagune/commit/2e40b83324e7abc9f51f4552661a074fe67403f4))
* add support to Muse Code agent ([ffc4c55](https://github.com/wellwelwel/lagune/commit/ffc4c5554ed7b217471e069a0dc722cca54c1cbf))
* add support to Qoder CN agent ([b409189](https://github.com/wellwelwel/lagune/commit/b409189b6197fdab0cb8441f6c14803bf47b61bc))
* add support to Snowflake CoCo agent ([0a6d021](https://github.com/wellwelwel/lagune/commit/0a6d02112be22e17167e4c70d0af12622e1c020e))
* add support to Xum agent ([460639b](https://github.com/wellwelwel/lagune/commit/460639b2e3d66cac00c73d0b31a13f7ce32bebb4))
* **agy:** ship agent skills in .agents/skills instead of the deprecated .agent/skills ([2ffe838](https://github.com/wellwelwel/lagune/commit/2ffe8380964249655ada513635f11af4548a13f1))
* **amp:** ship agent skills instead of deprecated custom commands ([ee7296a](https://github.com/wellwelwel/lagune/commit/ee7296a28d1685451f5353d3b9e1ffc68d95fa09))
* **cline:** ship agent skills instead of deprecated workflows ([65cbd52](https://github.com/wellwelwel/lagune/commit/65cbd526152492e79ae75711c5db5305ceb4c610))
* **codex:** ship agent skills in .agents/skills instead of the undocumented .codex/skills ([4a70082](https://github.com/wellwelwel/lagune/commit/4a7008214cabafb73a34926fd35df4f513bca16a))
* **continue:** ship markdown prompts instead of deprecated .prompt files ([1eb82f7](https://github.com/wellwelwel/lagune/commit/1eb82f7d4e12c3625bc15f0486c9bf2a174c883a))
* **copilot:** ship agent skills instead of deprecated prompt files ([2a1adac](https://github.com/wellwelwel/lagune/commit/2a1adac64556554617e9b9ac3b7d4746b8742957))
* **crush:** ship agent skills instead of undocumented custom commands ([e0c1b35](https://github.com/wellwelwel/lagune/commit/e0c1b3508a893900ca8f59b4a8306f474dd0547d))
* **factory:** ship agent skills instead of deprecated custom commands ([f7cd76b](https://github.com/wellwelwel/lagune/commit/f7cd76bf698990f44b630c08ecef42b0bb3c97f6))
* **inferencesh:** ship agent skills in .agents/skills instead of the unread .inferencesh/skills ([575c230](https://github.com/wellwelwel/lagune/commit/575c230fbc77c77b8a24069143eeff1f175cb541))
* **jazz:** ship agent skills in skills/ instead of the unread .jazz/skills ([ff00c23](https://github.com/wellwelwel/lagune/commit/ff00c23aea8f9341110c7e0295ad1acf5513a012))
* **kilocode:** ship agent skills instead of deprecated workflows ([900d4ec](https://github.com/wellwelwel/lagune/commit/900d4ec0bf3441af48d4a4be8864cdc4e5c2cad5))
* **openhands:** ship agent skills in .agents/skills instead of the deprecated .openhands/skills ([bd31cc8](https://github.com/wellwelwel/lagune/commit/bd31cc89dbf3c5cf417ca9a2d12a15fcf3ff8651))
* reuse agent commands through symlinks ([d367b3d](https://github.com/wellwelwel/lagune/commit/d367b3d7ff59e3be62701248d95777d7691735e0))
* **shai:** ship agent skills in .shai/skills instead of the unread .shai/commands ([c4e26d4](https://github.com/wellwelwel/lagune/commit/c4e26d4fb4196b8707371542dc44a1e30f96716c))
* validate memory artifacts after each phase ([e33a071](https://github.com/wellwelwel/lagune/commit/e33a071b19e092222548a59565e48cd51ede5b97))
* **zencoder:** ship agent skills in .agents/skills instead of the deprecated .zencoder/skills ([3fc1a68](https://github.com/wellwelwel/lagune/commit/3fc1a68c95ea737d3053d736c2c9756f1b51d18e))
* **zenflow:** ship agent skills in .agents/skills instead of the deprecated .zencoder/skills ([3ae0cda](https://github.com/wellwelwel/lagune/commit/3ae0cdac521c0cdd0cf21d2b076e5a0687a3e573))


### Bug Fixes

* **costrict:** ship commands in .roo/commands instead of the unread .cospec/commands ([d816b90](https://github.com/wellwelwel/lagune/commit/d816b9089b5329727682181137dba7734178d447))
* **dashboard:** prompt each side quest with its own text ([7c2391b](https://github.com/wellwelwel/lagune/commit/7c2391b00247d56e53501937be00b79e6e428bf1))
* **forge:** name each command so Forge lists all of them ([8ec4cf4](https://github.com/wellwelwel/lagune/commit/8ec4cf49af96015d1767a24075d4ee4457f189d8))
* **goose:** declare the args parameter the recipe prompt uses ([32314a4](https://github.com/wellwelwel/lagune/commit/32314a4e65137b487c4c13724301a1e474b1fa10))
* remove harden's confirmation gate ([d89ad09](https://github.com/wellwelwel/lagune/commit/d89ad09faecb5b7c23fd9e06bdd2a09162392d5d))

## [0.14.0](https://github.com/wellwelwel/lagune/compare/v0.13.0...v0.14.0) (2026-08-04)


### Features

* add specialization in `sql` defense ([06ee7ad](https://github.com/wellwelwel/lagune/commit/06ee7ad156c86392f3fced6aa1afd83274122c22))
* **skills:** name the decoy controls that pass for closure ([aa85fcb](https://github.com/wellwelwel/lagune/commit/aa85fcb70f767f643018aec750fbbe2aefbc171a))
* **skills:** stop a single correct control from reading as a closed risk ([90bca6f](https://github.com/wellwelwel/lagune/commit/90bca6f943842027d458ac06ac2d623b4460f8c7))


### Bug Fixes

* **dashboard:** display reason and veredicts for rejects ([f9c1786](https://github.com/wellwelwel/lagune/commit/f9c17862b43ff54c572a75e9289ad4d4041e3689))

## [0.13.0](https://github.com/wellwelwel/lagune/compare/v0.12.0...v0.13.0) (2026-07-24)


### Features

* add `agent` hook to llm ([7d1ce8c](https://github.com/wellwelwel/lagune/commit/7d1ce8c6c90e3ac24ca786fa6fc880dacfa39fe5))
* add `cors` hook to http-request ([ff70cca](https://github.com/wellwelwel/lagune/commit/ff70cca39575248742bc20208ab8f1688b1b011d))
* add `crypto` hook to crypto ([55f6c1d](https://github.com/wellwelwel/lagune/commit/55f6c1d4e21e02a9b8e1193b1602d590b11ceeef))
* add `infra` hook to infra ([2bc59ab](https://github.com/wellwelwel/lagune/commit/2bc59abbdf443acf31ec58e3cb4b2763aff8447a))
* add `interpreter` hook to interpreter ([cea5899](https://github.com/wellwelwel/lagune/commit/cea589924350aab9442687ae65b361d8dfbda306))
* add `jwt` hook to federation ([8a14b0c](https://github.com/wellwelwel/lagune/commit/8a14b0cf8bbe43242c92a45d65c5c578b4ebbfbe))
* add `secrets` hook to secrets ([4271944](https://github.com/wellwelwel/lagune/commit/4271944d258c42d27c374968bc6742d6f75d3813))

## [0.12.0](https://github.com/wellwelwel/lagune/compare/v0.11.0...v0.12.0) (2026-07-14)


### Features

* **skills:** name decoy controls that don't close a risk ([cc7d365](https://github.com/wellwelwel/lagune/commit/cc7d365d29cf819020dc6a9b18b377dc556c2617))

## [0.11.0](https://github.com/wellwelwel/lagune/compare/v0.10.0...v0.11.0) (2026-07-12)


### Features

* add support to AdaL agent ([f2adcd5](https://github.com/wellwelwel/lagune/commit/f2adcd5c355d2483c8404efa4c0547fdd38e12ec))
* add support to AiderDesk agent ([7b35044](https://github.com/wellwelwel/lagune/commit/7b3504419dee67a29b38b7756a3b047febd90228))
* add support to AstrBot agent ([7f7d1c9](https://github.com/wellwelwel/lagune/commit/7f7d1c9e3baeb3810362a489387b4b1862a6710c))
* add support to Autohand Code CLI agent ([eb69d89](https://github.com/wellwelwel/lagune/commit/eb69d89550e6b5fb10e6c5b72c8d2a4f82b4facc))
* add support to Code Studio agent ([0d69691](https://github.com/wellwelwel/lagune/commit/0d69691de950fe782d461dfae2bf064830d09683))
* add support to CodeArts Agent (Huawei) agent ([7d53ec2](https://github.com/wellwelwel/lagune/commit/7d53ec2309f4ba8e70cf5da6c21d6063780be8f0))
* add support to Codemaker agent ([3a4bce5](https://github.com/wellwelwel/lagune/commit/3a4bce5846b68965dd6a0f053fa678db74f514ec))
* add support to Command Code agent ([c10e189](https://github.com/wellwelwel/lagune/commit/c10e18932909c054e467da87b60d51ae9218901b))
* add support to Cortex Code (Snowflake) agent ([ce2a885](https://github.com/wellwelwel/lagune/commit/ce2a885828605ad88397bb3b03e799d94c70cd06))
* add support to Deep Agents (LangChain) agent ([4514bf0](https://github.com/wellwelwel/lagune/commit/4514bf091f6caa365d804400b87624a934f5a268))
* add support to Dexto agent ([7941ede](https://github.com/wellwelwel/lagune/commit/7941ede2448dabee0a879c5274bb61fa4550b7dd))
* add support to Eve agent ([f638779](https://github.com/wellwelwel/lagune/commit/f638779687b0a8be34597e070c1ac6daa868b8fe))
* add support to Firebender agent ([1f9cddc](https://github.com/wellwelwel/lagune/commit/1f9cddc2667a327e99daaa1e8a53a2c2d18f950f))
* add support to inference.sh agent ([4d61414](https://github.com/wellwelwel/lagune/commit/4d614140546c5e95fc0a299ec30f03b913cd2b60))
* add support to Jazz agent ([1dcb809](https://github.com/wellwelwel/lagune/commit/1dcb809ecadecb4fe80cc47f75cb8f909b0a93b8))
* add support to Kode agent ([057d769](https://github.com/wellwelwel/lagune/commit/057d7696a30e0735a9c77812e965ba2bdc461f84))
* add support to Loaf agent ([ab98e9a](https://github.com/wellwelwel/lagune/commit/ab98e9ad9a374be24cc1acac8cd7e8464ac34c7e))
* add support to MCPJam agent ([3c20485](https://github.com/wellwelwel/lagune/commit/3c20485c7e5cd0ab60e79093db5addb12d0d2902))
* add support to Moxby agent ([73d2a4f](https://github.com/wellwelwel/lagune/commit/73d2a4f79ef2154bdae44079c3123822925a6804))
* add support to Mux agent ([ac6e16d](https://github.com/wellwelwel/lagune/commit/ac6e16d516f00ac5087bc5135e5edb1527c77cf1))
* add support to Neovate agent ([687f87c](https://github.com/wellwelwel/lagune/commit/687f87cbfadc11d67a25c97f1f36116ddf56e191))
* add support to Ona agent ([a9f1b02](https://github.com/wellwelwel/lagune/commit/a9f1b026fc6903aa3f6b2327021a691f45049989))
* add support to OpenClaw agent ([4344d6e](https://github.com/wellwelwel/lagune/commit/4344d6e4c0b17961106388f35236d0c628a86c1b))
* add support to OpenHands agent ([b127d94](https://github.com/wellwelwel/lagune/commit/b127d94c27d56befe2f9852049b719bb3dd7760f))
* add support to Pochi agent ([0e91184](https://github.com/wellwelwel/lagune/commit/0e91184051e5f2ad944278cb99fde237061c41d5))
* add support to PromptScript agent ([75224da](https://github.com/wellwelwel/lagune/commit/75224da02a5fdbce9f17b5eaf935a993b3ddf595))
* add support to Reasonix agent ([bff0abb](https://github.com/wellwelwel/lagune/commit/bff0abb41cbf0306b05974543c27033aafd68a2c))
* add support to Replit agent ([0c07ede](https://github.com/wellwelwel/lagune/commit/0c07edeef2814bb987dbb8b8864eb00782ad6393))
* add support to Terramind agent ([776df75](https://github.com/wellwelwel/lagune/commit/776df75dba77b3450504095f36ddb7390e2e5d10))
* add support to Tinycloud agent ([3ff44b3](https://github.com/wellwelwel/lagune/commit/3ff44b3e92955531f6ee82c5f8b6e6531e2e9bc7))
* add support to Warp agent ([da04575](https://github.com/wellwelwel/lagune/commit/da04575b0c9aa00b42f5f64dbd4042fb9a79a1a3))
* add support to ZCode agent ([e5370c0](https://github.com/wellwelwel/lagune/commit/e5370c0197257d66fefff851d8eb6d395f3389d8))
* add support to Zed agent ([3c57ebb](https://github.com/wellwelwel/lagune/commit/3c57ebb7e8cc81ac643e908a80ae37742b29dc86))
* add support to Zencoder agent ([9eb84ac](https://github.com/wellwelwel/lagune/commit/9eb84acd7621f086a60a89f85c6413eac000799b))
* add support to Zenflow agent ([b8d1329](https://github.com/wellwelwel/lagune/commit/b8d1329240451488f9095b01fa5eae317c76ad4b))

## [0.10.0](https://github.com/wellwelwel/lagune/compare/v0.9.2...v0.10.0) (2026-07-10)


### Features

* add `migrate` command for legacy `.bluespec/` installs ([488b5d1](https://github.com/wellwelwel/lagune/commit/488b5d1415494604eb045aa9433fb23350788fe3))


### Bug Fixes

* improve the order of CLI agents ([1d150e7](https://github.com/wellwelwel/lagune/commit/1d150e728ba1fe4bb8c751e8a8b3f31d452fb244))

## [0.9.2](https://github.com/wellwelwel/lagune/compare/v0.9.1...v0.9.2) (2026-07-10)


### Miscellaneous Chores

* release 0.9.2 ([657c930](https://github.com/wellwelwel/lagune/commit/657c9304898a182c320b116c9ac2302cf7d3bf6b))

## [0.9.1](https://github.com/wellwelwel/blue-spec/compare/v0.9.0...v0.9.1) (2026-07-08)


### Bug Fixes

* ensure `/.bluespec/proofs` is git ignored on init ([9a36756](https://github.com/wellwelwel/blue-spec/commit/9a3675695efd6665f4e348e9116fc2132f657fc0))
* mark scaffolded commands as internal (skills.sh convention) ([735369e](https://github.com/wellwelwel/blue-spec/commit/735369ed1ae71133c66fd6ce5ad19efc9b021454))
* remove `all` skill management ([db47814](https://github.com/wellwelwel/blue-spec/commit/db4781443b57d408c925dad89a010f7b8ee022ef))

## [0.9.0](https://github.com/wellwelwel/blue-spec/compare/v0.8.0...v0.9.0) (2026-07-06)


### Features

* create `bluespec` universal command ([2934e95](https://github.com/wellwelwel/blue-spec/commit/2934e953861d3a168fd9e3d1155198b522a9460f))
* improve sub-skill listing for weaker agents ([8c69d9d](https://github.com/wellwelwel/blue-spec/commit/8c69d9d2ed148fd9e0c17e03719fc3435153d1f7))
* introduce a local and private Dashboard ([#11](https://github.com/wellwelwel/blue-spec/issues/11)) ([4a3f07b](https://github.com/wellwelwel/blue-spec/commit/4a3f07beb8167018fb94d645426d7467a28e2fa5))
* keep the history of all past runs ([73e9393](https://github.com/wellwelwel/blue-spec/commit/73e9393c7038b83fa2ae77c712b34cca9bd26243))
* **plan:** rate each finding by CVSS v4.0 category and score ([f13acd9](https://github.com/wellwelwel/blue-spec/commit/f13acd9909fa0d20f7353d2db9d9ab261daacb19))


### Bug Fixes

* **dashboard:** improve history layout ([aa22aa8](https://github.com/wellwelwel/blue-spec/commit/aa22aa8ecc0bc72ed7dd70408cab20e3bea7ee52))
* ensure `bluespec` universal command is git ignored by default ([c40ecad](https://github.com/wellwelwel/blue-spec/commit/c40ecad978f19e8124c933ba3e31c21d16e3e6d3))

## [0.8.0](https://github.com/wellwelwel/blue-spec/compare/v0.7.0...v0.8.0) (2026-07-02)


### Features

* **cli:** add `pull` command to reinstall Blue Spec from the manifest ([9d288b1](https://github.com/wellwelwel/blue-spec/commit/9d288b1c6888c7e2dbc70e5cd0384cfee4d3dc6d))
* mature the `harden` command through charter's principles ([4e27678](https://github.com/wellwelwel/blue-spec/commit/4e27678f473f5257fa2d7d2da324b74f6bd6b4c3))
* mature the `verify` command ([61583d1](https://github.com/wellwelwel/blue-spec/commit/61583d15b6a3027c9210240209aa18125c4bdf35))


### Bug Fixes

* condense Skills and commands descriptions ([0399b27](https://github.com/wellwelwel/blue-spec/commit/0399b27e57733888ef79de0d6b6d05e36c445a94))

## [0.7.0](https://github.com/wellwelwel/blue-spec/compare/v0.6.0...v0.7.0) (2026-06-30)


### Features

* **cli:** add `update` command ([39fdac3](https://github.com/wellwelwel/blue-spec/commit/39fdac33a3a8db943c417180fda6aab3ec34931d))
* mature the `detect` command ([9478325](https://github.com/wellwelwel/blue-spec/commit/9478325da5134f84d4635c3b5bc8f80031897f06))
* mature the `plan` command ([d0493b5](https://github.com/wellwelwel/blue-spec/commit/d0493b568c27913ab060e0e11b2103c1ca25a77b))


### Bug Fixes

* align `harden` with the new `plan` apprach ([22e2c40](https://github.com/wellwelwel/blue-spec/commit/22e2c402c42184986320eda5a0b7e9f9bc425d0b))
* **cli:** improve `init` DX ([db48e8d](https://github.com/wellwelwel/blue-spec/commit/db48e8dbf4cfa66eb86bbedb95029922c5c053c4))
* **hooks:** improve output for agents and humans ([96de8e7](https://github.com/wellwelwel/blue-spec/commit/96de8e74f373254081212397f0e7925d2025c133))
* improve templates overview ([c754613](https://github.com/wellwelwel/blue-spec/commit/c754613da39ad66b0bf88a1e95ad3d1189c87b34))

## [0.6.0](https://github.com/wellwelwel/blue-spec/compare/v0.5.0...v0.6.0) (2026-06-26)


### Features

* add comprehensive specialization in `OWASP` tracks ([31fe9c9](https://github.com/wellwelwel/blue-spec/commit/31fe9c9c369a1eb79f574e4673cf36ade3b280cc))
* add specialization in `.NET` defense ([7397bb7](https://github.com/wellwelwel/blue-spec/commit/7397bb7fd81deaab555a86995ff3059376a03452))
* add specialization in `Infrastructure` defense ([7017420](https://github.com/wellwelwel/blue-spec/commit/7017420cecad03483229cf3423407509eb422700))
* add specialization in `LLM` defense ([0e42f47](https://github.com/wellwelwel/blue-spec/commit/0e42f475e4f428d8e395b5d53f693e7422202d3c))
* add specialization in `Lovable` and `Supabase` defense ([1dd1977](https://github.com/wellwelwel/blue-spec/commit/1dd19771492a0eb848a462f7714443da201ef169))
* improve CLI layout and interactivity (`TTY`) ([df3fb95](https://github.com/wellwelwel/blue-spec/commit/df3fb95a5cf986e50f4de341eab73d7712bb0194))


### Bug Fixes

* drop `list` hook ([b517f4d](https://github.com/wellwelwel/blue-spec/commit/b517f4d49b61d06d06efa52761b1e1af860793d8))

## [0.5.0](https://github.com/wellwelwel/blue-spec/compare/v0.4.0...v0.5.0) (2026-06-26)


### Features

* add specialization in `C` and `C++` defense ([e274060](https://github.com/wellwelwel/blue-spec/commit/e274060d1b1e0051bd4931f78cf28e3799eb8ff6))
* add specialization in `Golang` defense ([8d5737f](https://github.com/wellwelwel/blue-spec/commit/8d5737f4a715c9c29186f55b8d28c903eabac53a))
* add specialization in `Java` defense ([b7708af](https://github.com/wellwelwel/blue-spec/commit/b7708afbfd4aefca67066d78535f4affee07c305))
* add specialization in `PHP` defense ([ac264e8](https://github.com/wellwelwel/blue-spec/commit/ac264e8879c513c178c5f95b2d1660c37e5e80df))
* add specialization in `Python` defense ([d3bb5f4](https://github.com/wellwelwel/blue-spec/commit/d3bb5f420b11c3731e181792357932fdd02d2156))
* add specialization in `Ruby` defense ([740b5f4](https://github.com/wellwelwel/blue-spec/commit/740b5f43e63a1ad047b2829826cd227a7ff20d88))
* add specialization in `Rust` defense ([cead4b5](https://github.com/wellwelwel/blue-spec/commit/cead4b55bb02a9869f11e8635fa6916ae6e770cb))
* add specialization in SSRF defense ([be1baba](https://github.com/wellwelwel/blue-spec/commit/be1babaf63a11520cbdfb35b33c7a36ab6c6b584))
* support skills by categories ([a04b969](https://github.com/wellwelwel/blue-spec/commit/a04b969f08fc925456cd618f7857061c8bee6f5f))

## [0.4.0](https://github.com/wellwelwel/blue-spec/compare/v0.3.0...v0.4.0) (2026-06-24)


### Features

* create security reports and PoCs from detections ([#5](https://github.com/wellwelwel/blue-spec/issues/5)) ([cf9eafe](https://github.com/wellwelwel/blue-spec/commit/cf9eafe095ee98f20796f395703f2d888984d14f))

## [0.3.0](https://github.com/wellwelwel/blue-spec/compare/v0.2.0...v0.3.0) (2026-06-22)


### Features

* **cli:** search for agents dynamically ([#3](https://github.com/wellwelwel/blue-spec/issues/3)) ([18b88c4](https://github.com/wellwelwel/blue-spec/commit/18b88c49bc76b506032892e4392e36ab56ff9406))
* mature the `charter` command ([4f463f3](https://github.com/wellwelwel/blue-spec/commit/4f463f3b66bd5b36551c080d2eab73d2a8f61908))

## [0.2.0](https://github.com/wellwelwel/blue-spec/compare/v0.1.1...v0.2.0) (2026-06-19)


### Features

* initial commit ([96f1ff5](https://github.com/wellwelwel/blue-spec/commit/96f1ff538803b5b99857a065db55552405071cfe))
* user-defined sub-skills via `/bluespec.specialize` ([dfc62c3](https://github.com/wellwelwel/blue-spec/commit/dfc62c33097a51ba419fcc4c950b3cbd3acb8fca))


### Bug Fixes

* flexibilize sub-skills rules ([6ae766b](https://github.com/wellwelwel/blue-spec/commit/6ae766b6ab4cb087491752f06d07c9569da51969))


### Miscellaneous Chores

* release 0.1.2 ([2650f3b](https://github.com/wellwelwel/blue-spec/commit/2650f3b13eb226f1e99fffb244c72e817fc30eb1))
* release 0.2.0 ([e5cae65](https://github.com/wellwelwel/blue-spec/commit/e5cae657a333641162144aa03b78f0c4e2cfaff3))
