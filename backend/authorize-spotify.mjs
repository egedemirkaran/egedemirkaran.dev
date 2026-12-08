import { randomBytes } from 'node:crypto';
import { readFile, writeFile } from 'node:fs/promises';
import { createServer } from 'node:http';
import { loadEnvFile } from 'node:process';
import { fileURLToPath } from 'node:url';

const envFile = fileURLToPath(new URL('./.env', import.meta.url));
const redirectUri = 'http://127.0.0.1:8888/callback';

async function authorize() {
    loadEnvFile(envFile);
    const { SPOTIFY_CLIENT_ID: clientId, SPOTIFY_CLIENT_SECRET: clientSecret } = process.env;
    if (!clientId || !clientSecret) throw new Error('Set SPOTIFY_CLIENT_ID and SPOTIFY_CLIENT_SECRET in .env.');

    const state = randomBytes(24).toString('base64url');
    const consent = new URL('https://accounts.spotify.com/authorize');
    consent.search = new URLSearchParams({
        client_id: clientId,
        response_type: 'code',
        redirect_uri: redirectUri,
        scope: 'user-read-currently-playing',
        state,
        show_dialog: 'true',
    });

    let handled = false;
    const server = createServer(async (request, response) => {
        const callback = new URL(request.url, redirectUri);
        if (request.method !== 'GET' || callback.pathname !== '/callback' || callback.searchParams.get('state') !== state) {
            response.writeHead(404).end();
            return;
        }

        if (handled) {
            response.writeHead(409).end();
            return;
        }
        handled = true;

        try {
            const code = callback.searchParams.get('code');
            if (!code) throw new Error('Spotify authorization was declined.');
            const tokenResponse = await fetch('https://accounts.spotify.com/api/token', {
                method: 'POST',
                headers: { Authorization: `Basic ${Buffer.from(`${clientId}:${clientSecret}`).toString('base64')}` },
                body: new URLSearchParams({ grant_type: 'authorization_code', code, redirect_uri: redirectUri }),
                signal: AbortSignal.timeout(10_000),
            });
            if (!tokenResponse.ok) throw new Error(`Spotify token exchange failed (HTTP ${tokenResponse.status}).`);
            const { refresh_token: token } = await tokenResponse.json();
            if (typeof token !== 'string' || !/^[A-Za-z0-9_.~+/=-]+$/.test(token)) {
                throw new Error('Spotify did not return a usable refresh token.');
            }

            const env = await readFile(envFile, 'utf8');
            const updated = env.replace(/^\s*(?:export\s+)?SPOTIFY_REFRESH_TOKEN=.*$/gm, '').trimEnd();
            await writeFile(envFile, `${updated}\nSPOTIFY_REFRESH_TOKEN=${token}\n`, { mode: 0o600 });
            response.writeHead(200, { 'Content-Type': 'text/plain; charset=utf-8' }).end('Spotify connected. You can close this tab.');
            console.log('Refresh token saved to .env.');
        } catch (error) {
            response.writeHead(400).end('Spotify setup failed. Check the terminal.');
            console.error(error.message);
            process.exitCode = 1;
        } finally {
            clearTimeout(timeout);
            server.close();
        }
    });

    const timeout = setTimeout(() => {
        console.error('Spotify authorization timed out.');
        process.exitCode = 1;
        server.closeAllConnections();
        server.close();
    }, 300_000);

    server.on('error', (error) => {
        clearTimeout(timeout);
        console.error(`Could not open the Spotify callback server (${error.code}).`);
        process.exitCode = 1;
    });
    server.listen(8888, '127.0.0.1', () => {
        console.log(`Open this URL in your browser and authorize the portfolio:\n${consent}`);
    });
}

authorize().catch((error) => {
    console.error(error.code === 'ENOENT' ? 'Copy .env.example to .env first.' : error.message);
    process.exitCode = 1;
});
