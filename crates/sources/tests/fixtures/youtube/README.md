# YouTube fixtures

Responses of `GET https://www.googleapis.com/youtube/v3/channels?part=id&forHandle=@<handle>`
(YouTube Data API v3, `channels.list`). They are written after Google's documented response
and error shapes, not recorded: recording needs an API key, and none is committed. Values
(ids, etags, project numbers) are made up. To replace one with a real answer, call the
endpoint with your own key and strip the key from anything you save.

- `channel-found.json`: a channel has the handle (`items` has one channel).
- `channel-not-found.json`: nobody has it (Google leaves `items` out).
- `quota-exceeded.json`, `rate-limit-exceeded.json`: `403`, the daily quota or the request
  rate is used up.
- `key-invalid.json`: `400`, the key is rejected.
- `forbidden.json`: `403` for another reason (the API is not enabled for the key's project).
