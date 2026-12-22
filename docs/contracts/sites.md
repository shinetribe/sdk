# Sites CLI contract

Sites Studio owns the HTTP API under `/platform/v1`. The Sites developer guide
documents the customer workflow. Send requests to the Sites control-plane HTTPS
origin. The SDK rejects redirects and accepts JSON responses up to 64 KiB.

| Operation | Route | Success |
| --- | --- | --- |
| Start sign-in | `POST /cli/device-authorization` | `200` with `device_code`, `user_code`, `verification_uri`, `expires_in`, `interval` |
| Poll sign-in | `POST /cli/device-token` | `200` with `access_token`, `token_type: Bearer`, `scope: sites.git-publish` |
| Revoke session | `DELETE /cli/session` | `204` when revoked, or `401` if already invalid |
| Resolve Site | `GET /sites/resolve?site_id=…` or `?hostname=…` | `200` with `siteId`, `sourceRef`, `repository`, `platformHostname`, `registeredHostnames` |
| Submit Git publication | `POST /sites/{siteId}/publication-jobs` | `202` with `jobId` and `siteId` |
| Read status | `GET /sites/{siteId}/publication-jobs/{jobId}` | `200` with schema `sites.publish-job.v1` |
| Read transcript | `GET /sites/{siteId}/publication-jobs/{jobId}/transcript?after=…` | `200` with events, `nextCursor`, `more`, and `truncated` |

The sign-in routes accept form data. Send `client_id=sites-cli` on both and add
`device_code` and `grant_type=urn:ietf:params:oauth:grant-type:device_code` when
polling. Show the user the returned code and the same-origin `/confirm/device`
URL. Wait at least `interval` seconds between polls. A `400` with
`authorization_pending` means poll again. `slow_down` adds five seconds to the
polling interval. Stop on expiration, denial, or any other failure.

Send the device credential as `Authorization: Bearer …` for the other routes.
Publications require recent sign-in and `release.publish` for the selected Site.
Submit `{"expectedCommit":"<full Git object ID>"}` after pushing that commit to
the bound ref. Send `Idempotency-Key` with 1–128 visible ASCII characters. Repeat
the same Site, commit, and key after an uncertain response. A reused key with a
different commit is a conflict. Authentication failures require a new device
sign-in before replay.

An accepted job can be waiting for remote Git observation with a null
`publicationOperationId`. Status follows the requested job through `ready`,
`failed`, `cancelled`, or `superseded`. A transcript is exclusive of `after`.
Use its `nextCursor` for the next read, and drain immediately while `more` is
true. An unlinked job can have an empty transcript. A `truncated` page indicates
that older entries are no longer available.
