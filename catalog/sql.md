# SQL database vulnerabilities

> - This knowledge extends your judgment. Apply what fits the project and keep reasoning beyond the list.
> - Source: OWASP, "SQL Injection Prevention", "Query Parameterization", and "Database Security" Cheat Sheets, CWE-89, and the MySQL, MariaDB, PostgreSQL, SQL Server, Oracle, and SQLite manuals.

## Rules

- This specialization audits and explains.
- By default, it never rewrites your code.

## What to look for

This terrain is the **relational database the application queries**: the statement the code or the database builds, the driver and connection that carry it, the account it connects as and the engine features that account reaches, and what a query returns, logs, and costs. A non-relational store is `interpreter`, a connection credential and the file holding it are `secrets`, the ownership rule a query enforces is `access-control`, **Supabase**'s row-level security is `supabase`, TLS beyond the database connection is `transport`, and key handling and the personal data a dump would expose are `crypto`.

### Value pasted into a statement

Input reaches the statement as text, through concatenation, interpolation, a format helper, a template, or a builder handed a finished string. A value pasted into `LIMIT` or `OFFSET`, a list joined into `IN (...)`, and an argument pasted into the `CALL` of a sound procedure are the same sink. An endpoint that shows no result is still a finding: a blind injection reads data back through a changed page, an error, or a delay.

Safer shape: bind every value as a parameter, the harmless-looking ones included, with one placeholder per list element or an array parameter (`= ANY($1)`), and a `LIMIT` the driver refuses to bind converted to an integer in code. Binding a joined list as one parameter is safe but matches nothing.

Does not close it:

- escaping the value (`addslashes`, `mysql_real_escape_string`, doubled quotes), which a GBK or Big5 connection charset or **MySQL**'s `NO_BACKSLASH_ESCAPES` defeats, and which leaves `%` and `_` alone,
- stripping quotes, rejecting keywords, or a web application firewall.

### Identifier or document path from the request

The request chooses a table, column, schema, sort direction, or a path into a document column (`#>`, `jsonb_set`, `JSON_EXTRACT`). A placeholder cannot carry an identifier, and one bound in `ORDER BY` silently sorts by a constant, so a passing test proves nothing. A bound document path still reaches any key.

Safer shape: map a request key to a code-defined name or path, and reject a key absent from the map.

Does not close it: quoting the identifier (`escapeIdentifier`, `quote_ident`, `QUOTENAME`, doubled backticks) with no map behind it.

### Wildcards in a bound pattern

A value bound into `LIKE` keeps `%` and `_` as wildcards, so a code, token, or email looked up with `LIKE` matches any row a `%` reaches.

Safer shape: compare with `=` where the value is exact, and otherwise escape `%`, `_`, and the escape character for the engine before binding.

### Binding the driver emulates

Some drivers escape each bound value and splice it into the statement themselves. **PHP**'s **PDO** does so on **MySQL** until `PDO::ATTR_EMULATE_PREPARES` is `false`, and the **Node.js** `mysql` package always does, with a backslash escape the server's `NO_BACKSLASH_ESCAPES` voids. A fragment built from input beside bound parameters, such as a backtick-quoted column or a clause, also lets a crafted value make the driver bind a `?` inside the fragment, a class reported across **PDO** drivers in 2025 and patched upstream. Read the connection options, wherever a framework sets them, and the server's mode.

Safer shape: the statement prepared by the engine (emulation off, or a driver that prepares on the server, such as `mysql2`'s `execute`), the runtime and driver patched, and no fragment built from input in a statement with bound parameters.

Does not close it: `prepare` and `execute` calls on an emulating connection, or a fragment passed through `PDO::quote` or escaped by hand.

### Value read back from the database

A value the application stored earlier, or one from a queue, a cache, or an internal service, is pasted into another query.

Safer shape: bind it like a request parameter, judging the sink rather than the origin.

Does not close it: escaping it on the way in.

### Dynamic SQL inside the database

A stored procedure, function, or trigger concatenates its arguments into a statement it executes, through `EXECUTE` in **PL/pgSQL**, `EXEC(@sql)` or `sp_executesql` in **SQL Server**, `EXECUTE IMMEDIATE` or `DBMS_SQL` in **Oracle**, or `PREPARE ... FROM` in **MySQL**.

Safer shape: a static body, and where the SQL must be dynamic, each value bound through the engine's own form (`EXECUTE ... USING`, `sp_executesql` with declared parameters) and each identifier taken from a code-defined set, optionally quoted with `format('%I')`, `quote_ident`, or `QUOTENAME`. Grant the procedure only the rights it needs.

Does not close it: moving the query into a procedure, or a parameterized helper (`sp_executesql`, `format()`) with a value or identifier still concatenated or passed through `%s`.

### Raw SQL through an ORM or query builder

The library's door back to raw SQL, in a condition, an ordering, or a grouping, takes a string the caller assembled: `knex.raw`, `whereRaw`, or `orderByRaw`, **Sequelize**'s `literal` or `query`, **Prisma**'s `$queryRawUnsafe`, `$executeRawUnsafe`, or `Prisma.raw`, **TypeORM**'s `query`, **Django**'s `raw`, `extra`, or `RawSQL`, **SQLAlchemy**'s `text`, **ActiveRecord**'s `where`, `order`, or `find_by_sql` with interpolation, **MyBatis**'s `${}` (`#{}` binds), and a **JDBC** `Statement`, **JPA**, or **Hibernate** query built by concatenation. A raw call with its values bound is not a finding.

Safer shape: the library's parameter form (`#{}`, a `PreparedStatement` with `?`, a tagged `$queryRaw`), and in a raw fragment every value bound and every identifier taken from a code-defined set, with the library patched.

Does not close it: the rest of the query going through the ORM, a `PreparedStatement` prepared from a concatenated string, or **Prisma**'s `$queryRaw` or `$executeRaw` called as a function on a string the code built.

### Request object that becomes query syntax

A request body parsed as JSON hands the query an object where a string was meant, and its keys or operators become syntax. The **Node.js** `mysql` package expands `{ "token": 1 }` bound to `token = ?` into ``token = `token` = 1``, and a **Prisma** filter takes an operator such as `{ "not": "" }`.

Safer shape: check that each request value is the scalar type its field expects before it reaches the query, or turn the expansion off (`stringifyObjects: true`).

### Over-privileged database account

The application connects as an administrator (`root`, `sa`, `postgres`), as the schema's owner, or as an account allowed to change the schema. Its signs are an administrative user in a connection string, the application creating or altering tables on startup (`synchronize: true`, `ddl-auto=update`, `sync({ alter: true })`, migrations run at boot), and one credential shared by the application and its migrations.

Safer shape: a runtime account holding only the data rights the application uses, schema changes on a separate credential only the migration step uses, and no ownership of the database, administrative right over the instance, or file privilege. Where the platform supports it, connect through its identity instead of a stored password.

### Row-level security the connection bypasses

A policy never applies to the table's owner, a superuser, or a role with `BYPASSRLS`, and a shared privileged account that checks ownership in the application's own code leaves the database one trusted caller. An identity set by a session-level `SET` on a pooled connection carries into the next request that borrows it.

Safer shape: queries under an account the policies apply to, never a superuser or a `BYPASSRLS` role, and the table's owner only once `ALTER TABLE ... FORCE ROW LEVEL SECURITY` is set, with the user's identity set per transaction through a bound call (`set_config('app.user_id', $1, true)`), never pasted.

Does not close it: row-level security enabled on the table.

### Engine features that reach the host

A configuration, container file, grant, or startup script leaves an account a door to the host: a server-side file read or write (`LOAD DATA INFILE`, `SELECT ... INTO OUTFILE`, `COPY` to or from a file, `pg_read_file`, `OPENROWSET`, `UTL_FILE`), a command (`xp_cmdshell`, `COPY ... FROM PROGRAM`), code loaded at runtime (an untrusted procedural language, **SQLite**'s `load_extension`), or another database file attached (**SQLite**'s `ATTACH`). Its signs include the **MySQL** `FILE` privilege or `ALL PRIVILEGES ON *.*`, an empty `secure_file_priv`, the `pg_read_server_files`, `pg_write_server_files`, or `pg_execute_server_program` role, and `sp_configure` enabling `xp_cmdshell`. Most of these ship disabled, so one enabled is itself the finding.

Safer shape: the vendor's hardening step, sample databases and default accounts removed, and command execution, runtime-loaded code, and file privileges off for every account the application uses, with any server-side file access it needs scoped to one directory.

### Client file a rogue MySQL server reads

In the **MySQL** and **MariaDB** protocol the server names the file `LOAD DATA LOCAL INFILE` sends, so a malicious or intercepted server reads any file the application can. Only the client's setting decides it, since a rogue server asks regardless. Look for a connection option that turns it on (`PDO::MYSQL_ATTR_LOCAL_INFILE`, `MYSQLI_OPT_LOCAL_INFILE`, `local_infile`, `allowLoadLocalInfile`, `allowAllFiles`) and for a driver whose default is on, such as the **Node.js** `mysql` package without `localInfile: false`.

Safer shape: the client capability off, and where an import needs it, pinned to one directory through the driver's option (`PDO::MYSQL_ATTR_LOCAL_INFILE_DIRECTORY`, `allowLoadLocalInfileInPath`), with the server's certificate verified.

Does not close it: a server-side restriction, such as `secure_file_priv` or `local_infile` turned off on the server.

### Database connection without verified TLS

The connection runs in the clear (`sslmode=disable`, `Encrypt=false`) or skips checking the server's certificate and hostname: `sslmode=require` or `prefer`, **MySQL**'s `ssl-mode=REQUIRED`, `TrustServerCertificate=true`, **JDBC**'s `verifyServerCertificate=false` or `trustServerCertificate=true`, or `rejectUnauthorized: false`. **Prisma**'s query engine checks the certificate only with `sslaccept=strict`, whatever `sslmode` says.

Safer shape: encryption with the certificate chain and hostname verified, such as `sslmode=verify-full`, `ssl-mode=VERIFY_IDENTITY`, or **Prisma**'s `sslaccept=strict`.

### Database reachable beyond its network

The engine is published past the services that need it: a container port mapping such as `3306:3306` or `5432:5432` on a public host, `listen_addresses = '*'` with a `pg_hba.conf` line admitting `0.0.0.0/0`, or a firewall rule open to the internet.

Safer shape: the database on a private network, reachable only by the services that need it.

### Database error returned to the caller

A response carries the engine's error (`err.message`, the failing statement, a stack trace).

Safer shape: a generic failure to the caller, with the engine's message kept in the server-side log.

### Columns the feature never uses

`SELECT *`, or an ORM entity returned whole, ships password hashes, tokens, and personal data into responses and logs.

Safer shape: select only the columns the feature uses.

### Statement values written to a log

Statement logging (`log_statement = 'all'`, **MySQL**'s general or slow query log), an ORM's SQL or debug logging (`logging: console.log`, `debug: true`, **Hibernate**'s bind trace), or a query wrapper that logs its parameters records every bound value.

Safer shape: statement logging off in production, or configured to omit parameter values.

### Query without a ceiling

The request decides how much work the database does: a listing that returns every row of a growing table, a page size the caller can raise without a maximum, a search whose pattern starts with `%`, a filter the caller can make arbitrarily expensive, or a transaction held open with its locks.

Safer shape: pagination by default with a maximum page size the caller cannot exceed, a statement timeout on the engine or the connection (`statement_timeout`, `max_execution_time`), short transactions, and a pool that fails fast when no connection is free.

## How to act on the result

- **In detect (detection):** each path from an untrusted value to a statement the engine parses and each configuration the blocks name is a finding, named by its block. A statement assembled only from code-defined text is not a finding, and a value read back from the database is untrusted. Where a risk depends on a version or a driver default, confirm the one in use before recording it. For each account finding, also record a side quest under Not determined asking whether the live database grants the runtime account only the rights the application uses, and for each row-level-security finding, one asking whether the live table refuses a normal user another user's row. Name the account or the table, never the finding's name.
- **In verify (proof):** a control holds once its block's safer shape is in place and none of its forms or decoys remains. An injection or account control holds only on both axes: every input on the path bound or mapped, and that connection's account holding only the rights the application needs. Flawless binding under an owner or administrator account stays open, and so does a least-privileged account while a query on its connection still pastes input. A row-level-security control holds once its policy applies to the connecting account, a forced table's owner included. Neither the live database's grants nor its answer to a cross-user request keeps a finding open, not even as inconclusive. Point the summary at detect's side quest for each account and table a closed control covers, so the user never mistakes it for a database proven to enforce it.
