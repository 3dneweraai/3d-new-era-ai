// What the editor opens from its address: ?project=URL, or the demo home.
//
// A project kept in the account comes from the account's service with the
// person's cookie. The link that opens it — "Open editor" under a plan in
// Claude, ChatGPT and other chats — often lands in a browser that never
// signed in there: the desktop chat apps sign in in their own window and open
// links in the system browser. The service then answers with a redirect to
// its sign-in page, which the browser refuses to follow across origins, and
// the editor used to open an empty home without a word. Now it sends the
// person to sign in and back to the same link, once.

/** The query parameter that marks the trip back from signing in. */
export const SIGNED = "signed";

/**
 * Fetches the project the address names.
 *
 * Resolves to `{ name, bytes, updated }` (`null` when there is nothing to
 * open) or to `{ signIn }`, the address to send the tab to before trying
 * again. `updated` is when a cloud project last changed (ms since 1970), as
 * the account says, else `null`: the editor opens its own copy instead when
 * that copy holds work newer than this one.
 *
 * @param {string} href the page's own address
 * @param {typeof fetch} get the fetch to use
 */
export async function openProject(href, get = fetch) {
  const page = new URL(href);
  const params = page.searchParams;
  const url = params.get("project") ?? "../demo.newera";
  const service = params.get("relay") ?? "https://mcp.3dneweraai.com";
  const own = service.startsWith("https://") && url.startsWith(service + "/account/projects/");
  let response;
  try {
    // The sign-in redirect is caught here rather than followed: followed, it
    // fails as a CORS error that looks like any other network failure.
    response = await get(url, own
      ? { credentials: "include", redirect: "manual" }
      : { credentials: "same-origin" });
  } catch (_) {
    return { name: null, bytes: null };
  }
  const signedOut = response.type === "opaqueredirect" || response.status === 401
    || (response.status >= 300 && response.status < 400);
  if (own && signedOut) {
    // Back from signing in and still refused: open empty rather than loop.
    if (params.has(SIGNED)) return { name: null, bytes: null };
    params.set(SIGNED, "1");
    return { signIn: `${service}/login?return_to=${encodeURIComponent(page.href)}` };
  }
  if (!response.ok) return { name: null, bytes: null };
  const bytes = new Uint8Array(await response.arrayBuffer());
  const saved = /filename="([^"]+)"/.exec(response.headers.get("content-disposition") ?? "");
  const name = saved ? saved[1] : decodeURIComponent(url.split("/").pop());
  const stamp = Number(response.headers.get("x-newera-updated"));
  const updated = own && Number.isFinite(stamp) && stamp > 0 ? stamp : null;
  return { name, bytes, updated };
}
