import '../styles/globals.css'
import '../styles/nprogress.css'
import Head from 'next/head'
import Script from 'next/script';
import type { AppProps } from 'next/app';
import { Navbar } from '../components/Navbar';
import { SpotifyProvider } from '../util/spotify';
import { LanyardProvider } from '../util/lanyard';
import { WeatherProvider } from '../util/weather';
import { DISCORD_ID } from '../util/utils';
import Router, {useRouter} from 'next/router';
import { useEffect } from 'react';
import NProgress from 'nprogress';

const pages = [{ name: "Home", href: "/" }, { name: "Social", href: "/social" }];
const siteUrl = 'https://egedemirkaran.dev';

function MyApp({ Component, pageProps }: AppProps) {
    const {asPath, pathname} = useRouter();
    const pageUrl = pages.some(({ href }) => href === pathname) ? `${siteUrl}${pathname}` : null;
    useEffect(() => {
      const start = () => { NProgress.start(); };
      const finish = () => { NProgress.done(); };
      Router.events.on('routeChangeStart', start);
      Router.events.on('routeChangeComplete', finish);
      Router.events.on('routeChangeError', finish);
      return () => {
        Router.events.off('routeChangeStart', start);
        Router.events.off('routeChangeComplete', finish);
        Router.events.off('routeChangeError', finish);
      };
    }, []);
    const isSnowActive = process.env.NEXT_PUBLIC_SNOW !== 'false';
    return <SpotifyProvider>
      <div>
        <Navbar pages={pages}/>
      </div>

      <Head>
        <meta charSet ="utf-8" />
        <link rel="icon" type="image/png" href="/avatar.png" />
        <title>{asPath== "/" && "/home" || asPath }</title>
        <meta name="theme-color" content="#2f3136" />
        {pageUrl && <link rel="canonical" href={pageUrl} />}
        {pageUrl && <meta property="og:url" content={pageUrl} />}
        <link rel="apple-touch-icon" href="/avatar.png" />
      </Head>

      {isSnowActive && <Script src="/snowstorm.js" strategy="afterInteractive" />}
      <LanyardProvider id={DISCORD_ID}>
        <WeatherProvider>
          <Component {...pageProps}/>
        </WeatherProvider>
      </LanyardProvider>
    </SpotifyProvider>
}

export default MyApp;
