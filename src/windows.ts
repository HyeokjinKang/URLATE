import { logger } from "./logger";

const REPOSITORY = "HyeokjinKang/URLATE-x64";
const RELEASES_API = `https://api.github.com/repos/${REPOSITORY}/releases`;
const RELEASES_PAGE = `https://github.com/${REPOSITORY}/releases`;

const FETCH_TIMEOUT_MS = 5000;

// GitHub allows 60 unauthenticated API requests an hour from one address.
const CACHE_TTL_MS = 10 * 60 * 1000;

type Release = {
  tag_name: string;
  draft: boolean;
  assets: { name: string; browser_download_url: string }[];
};

let installer = RELEASES_PAGE;
let expiresAt = 0;
let pending: Promise<void> | null = null;

const findInstaller = (releases: Release[]): string | undefined =>
  releases
    .filter((release) => !release.draft)
    .sort((a, b) => b.tag_name.localeCompare(a.tag_name, "en", { numeric: true }))
    .flatMap(({ tag_name, assets }) => assets.filter(({ name }) => name === `URLATE-${tag_name}-windows-x64-setup.exe`))
    .at(0)?.browser_download_url;

const refresh = async () => {
  try {
    const response = await fetch(RELEASES_API, {
      headers: { Accept: "application/vnd.github+json", "User-Agent": "URLATE" },
      signal: AbortSignal.timeout(FETCH_TIMEOUT_MS),
    });
    if (!response.ok) throw new Error(`${response.status} ${response.statusText}`);
    installer = findInstaller((await response.json()) as Release[]) ?? RELEASES_PAGE;
  } catch (err) {
    logger.warn("Failed to look up the Windows installer", { error: err });
  }
  expiresAt = Date.now() + CACHE_TTL_MS;
};

/**
 * Address of the newest Windows installer, or of the release list while none is known.
 *
 * Pre-releases count as well, which GitHub leaves out of its "latest" release.
 */
export const windowsInstaller = async (): Promise<string> => {
  if (expiresAt <= Date.now()) {
    pending ??= refresh().finally(() => (pending = null));
    await pending;
  }
  return installer;
};
