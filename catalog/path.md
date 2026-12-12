# File path and filesystem vulnerabilities

> - This knowledge extends your judgment. Apply what fits the project and keep reasoning beyond the list.
> - Source: OWASP, <https://owasp.org/www-community/attacks/>.

## Rules

- This specialization audits and explains.
- By default, it never rewrites your code.

## What to look for

This terrain is **a local file the application reads, writes, deletes, serves, or loads by path**, where a value it does not fully control shapes the path, or where someone other than the application can write the place it loads from. A module or page the application executes or includes by a path from input is `interpreter`, a remote host, URL, or UNC share the server connects to is `network`, and an uploaded file's type, content, and size are `upload`.

### Path traversal (directory traversal)

A read, write, delete, or download takes its path from input: a download endpoint's `?file=report.pdf`, a language file chosen by a cookie, an avatar saved under the name its uploader gave, a log path from a settings field, or an archive entry's name or symlink entry (Zip Slip) in **Python**'s `tarfile.extractall` without `filter='data'`, a **Java** `ZipEntry.getName()` joined unchecked, or a **Node.js** unzip library. `../` climbs out of the base (`../../../../etc/passwd`, the app's `.env`, a private key, the source code), and an absolute path (`/etc/shadow`, `C:\Windows\...`) replaces the base in `path.resolve`, **Python**'s `os.path.join`, and **Java**'s `Path.resolve`. A filter that misses one form of `../` loses to it:

- percent-encoding and double encoding (`%2e%2e%2f`, `..%2f`, `%2e%2e%5c`, `%252e%252e%255c`), past a check that runs before the last decode,
- overlong UTF-8 (`..%c0%af`, `..%c1%9c`),
- `\` as a separator on **Windows**,
- nested sequences (`....//`, `..././`), which a single-pass strip turns back into `../`.

Safer shapes, where they fit:

- the input as a key into a code-defined `Map` or list of paths, rejecting a key it does not hold,
- the input as a leaf only, the code adding the directory and extension, matched whole against a tight allowlist that admits no `/`, `\`, `:`, `..`, or null byte, and rejected rather than stripped otherwise,
- every encoding layer decoded first, rejecting a value that still decodes, then the real path (`realpath`, `Path.toRealPath()`, `os.path.realpath`), the parent directory's for a file not yet written, confirmed inside the base by path parts (`os.path.commonpath`, `path.relative` giving neither `..` nor an absolute path, **Go**'s `filepath.IsLocal`) or by the base plus a separator, before every operation on it,
- each archive entry's path contained the same way before it is written, with symlink and hard-link entries refused (**Python**'s `filter='data'`),
- a call that confines resolution to a root (`openat2` with `RESOLVE_BENEATH`, **Go**'s `os.Root`, **Express**'s `res.sendFile` with `root`, **Flask**'s `send_from_directory`) over a root holding no secret or source code,
- against a link swapped in after the check, the file opened first (`O_NOFOLLOW`, or by handle) and the opened file checked.

Does not close it:

- a check on the raw input, or on the joined path before it is resolved, such as `startsWith(base)` on **Python**'s `os.path.join` or **Java**'s `new File(base, name)`,
- a prefix check without the trailing separator, or `os.path.commonprefix`, which compares characters, so `/srv/files-old` passes for `/srv/files`,
- a check that runs before a later decode,
- a check that follows no symlink (`path.normalize`, `path.resolve`, `Path.normalize()`, `URI.normalize()`, or a framework root) where the base can hold a link the application did not create, from an extracted archive or a cloned repository,
- a check, then a second open by path, where someone else can swap a part of it for a link in between,
- stripping `../` in a single pass, or an extension check or a fixed extension appended, which bound only the suffix.

### Null byte, NTFS stream, or Windows name form past a name check

A check reads a name the operating system reads another way:

- A null byte (`%00`, `\0`, `0x00`, or another encoding of it) ends the name for a C-level API, so `../../../../etc/passwd%00.pdf` passes an "ends in `.pdf`" check and an appended `.php` is cut off. **Node.js**, **Python** 3, **Java**, **Go**, and **PHP** since 5.3.4 refuse one, so only native code, an older runtime, or another program handed the name cuts it.
- On NTFS, `script.asp::$DATA` (or `script.asp:`) names the file's main stream, so an extension-keyed handler is skipped and the source served instead of run, as on **IIS**. A named stream (`upload:payload`) hides content from listings and from an upload validator reading only the visible file.
- **Windows** reads `secret.txt.`, `secret.txt `, and a trailing `/` or `\` as `secret.txt`, a reserved name (`CON`, `NUL`, `AUX`, `COM1`) as a device in any folder and with any extension, and an 8.3 short name (`PROGRA~1`) as its long name, past a comparison on the exact name or extension.

Safer shape: a device name, a null byte or other control character, a `:` past a drive letter, or a trailing `.`, space, or separator rejected before any file call, the path then contained as traversal requires, and every serve, run, or type decision keyed on the file's real identity, never on the requested name.

Does not close it: stripping the null byte or `::$DATA` instead of rejecting the name, or a check on the requested name's extension alone.

### Code or configuration loaded from a writable location (binary planting)

With no input involved, the application loads a library, plugin, helper binary, or config from a place someone else can write (CWE-114, CWE-426 untrusted search path):

- a bare name resolved through a search order or the working directory, as `LoadLibrary("DWMAPI.DLL")` is once a victim opens a document from an attacker's network share,
- a search path holding a writable directory: `LD_LIBRARY_PATH`, an `RPATH` of `$ORIGIN` in a writable directory, a `PATH` searched for a helper's bare name, or **Python**'s `sys.path` taking a planted module from the script's directory,
- an unquoted service path with a space, which **Windows** tries as `C:\Program.exe` before `C:\Program Files\App\svc.exe`,
- a program or plugin directory an installer leaves world-writable (`WININET.DLL` dropped beside the executable),
- a `require`, `import`, `dlopen`, or `Assembly.Load` of a path the deployment never locks down.

A traversal write or an upload landing in such a directory sets it up.

Safer shapes, where they fit:

- an absolute, code-defined path into a directory the application owns, never a bare name, the working directory, or a search path holding a writable directory, with a **Windows** DLL loaded through `SetDefaultDllDirectories` or `LoadLibraryEx` with `LOAD_LIBRARY_SEARCH_SYSTEM32`,
- a quoted service path, and every directory the application loads from or its service path crosses writable only by its owner or administrators,
- code from elsewhere verified before it runs by a signature against a pinned key or a hash against a known-good value fetched over an authenticated channel, as `interpreter` requires,
- uploads and generated files written under code-chosen names into a directory the application never loads from or serves as code.

Does not close it: a relative path the working directory resolves, such as `ctypes.CDLL('./libcodec.so')`.

## How to act on the result

- **In detect (detection):** a file call is a finding once a value an attacker can influence reaches its path, never for a path built only from code-defined parts, while a load from a writable location is a finding on the location, with no value to trace. Before calling a textual guard bypassed, cite a value that passes the code's own check yet reaches outside the base, and confirm the platform and runtime it depends on (a **Windows** host, the runtime's version and configuration). For each load-location finding, also record a side quest under Not determined asking whether the deployed directory is writable only by the account that owns it, named by the directory, never by the finding's name.
- **In verify (proof):** the control holds once its block's safer shape is in place on every file call the finding reaches and none of its decoys remains. A permission the repository's install or deploy files grant counts, while the deployed directory's own permissions never keep a finding open, not even as inconclusive: point the summary at detect's side quest for it.
