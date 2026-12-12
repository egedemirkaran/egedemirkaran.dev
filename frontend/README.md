# egedemirkaran.dev

Personal portfolio built with Next.js for [egedemirkaran.dev](https://egedemirkaran.dev). Discord presence and activity come from Lanyard. The browser connects directly to the [Rust/Axum backend](../backend/) for Spotify playback and weather at `https://pbackend.egedemirkaran.dev`.

Requires Node.js 22 or newer. Set `NEXT_PUBLIC_BACKEND_URL` at build time to override the backend origin. See [.env.example](.env.example) for available settings.

## License

The project is licensed under the [MIT License](../LICENSE). The bundled Barlow Condensed font has its own [OFL license](assets/fonts/OFL-Barlow-Condensed.txt).
