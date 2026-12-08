import { Html, Head, Main, NextScript } from 'next/document';

export default function Document() {
    return <Html lang="en" className="text-slate-200">
        <Head>
            <meta name="color-scheme" content="dark" />
        </Head>
        <body>
            <Main />
            <NextScript />
        </body>
    </Html>;
}
