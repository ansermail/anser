# Local IMAP client compatibility patch

Upstream `imap` 2.4.1, Apache-2.0/MIT.

NetEase returned a tagged completion for a different command (`a2` while the
client expected `a3`). Upstream `read_response_onto` asserted tag equality and
panicked the blocking connection task. The patch returns
`Error::Parse(ParseError::Unexpected(..))` instead. The application treats this
as a failed connection and discards the stream; it never accepts the mismatched
completion or sends another command on that connection.

Literal framing, authentication, TLS, response parsing and all write operations
are unchanged. The application regression uses the observed `a2`/`a3` mismatch
and verifies that only the current command is written and no following response
is consumed.


Also accept the RFC 8471 `MailboxDatum::Id` variant from the patched
`imap-proto`; it carries no mailbox state and is ignored when parsing mailbox
metadata. Tagged completion and all other response handling are unchanged.

UID SEARCH exposes an optional failure callback with the command phase, original
error, received response bytes and failing frame offset. The caller redacts the
bytes before logging. The callback does not send more commands or change how
the reader accepts a response or how the parser interprets a result.
