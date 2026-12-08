import type { NextPage } from 'next';
import Head from 'next/head';
import dynamic from 'next/dynamic';
import { useState } from 'react';
import { FaDiscord, FaGithub, FaSpotify, FaSteam } from 'react-icons/fa';
import { FiArrowDown, FiArrowUpRight } from 'react-icons/fi';
import { Activity } from '../components/Activity';
import { useLanyard } from '../util/lanyard';
import { DISCORD_ID, getFlags } from '../util/utils';
import styles from '../styles/Social.module.css';

const ListBadges = dynamic(() => import('../components/ListBadges').then(module => module.ListBadges));

const accounts = [
    { platform: 'GitHub', handle: 'egedemirkaran', url: 'https://github.com/egedemirkaran', Icon: FaGithub },
    { platform: 'Steam', handle: 'Justice', url: 'https://steamcommunity.com/id/Justice39/', Icon: FaSteam },
    { platform: 'Spotify', handle: 'Ege', url: 'https://open.spotify.com/user/3omx2kbvwzhmvizbhbpl5r4e0', Icon: FaSpotify },
];

const statusLabels = { online: 'Online', idle: 'Idle', dnd: 'Do not disturb', offline: 'Offline' };

function DiscordAvatar({ src }: { src: string }) {
    const [failed, setFailed] = useState(false);
    if (failed) return <FaDiscord aria-hidden="true" />;

    // eslint-disable-next-line @next/next/no-img-element -- Discord avatars may be animated.
    return <img src={src} alt="" width={64} height={64} decoding="async" onError={() => setFailed(true)} />;
}

const Social: NextPage = () => {
    const { presence, unavailable } = useLanyard();
    const profile = presence?.discord_user;
    const avatar = profile?.avatar;
    const avatarSrc = avatar && `https://cdn.discordapp.com/avatars/${DISCORD_ID}/${avatar}.${avatar.startsWith('a_') ? 'gif' : 'png'}?size=128`;
    const guild = profile?.primary_guild;
    const guildBadge = guild?.identity_enabled && guild.identity_guild_id && guild.tag && guild.badge
        ? `https://cdn.discordapp.com/clan-badges/${guild.identity_guild_id}/${guild.badge}.png?size=32`
        : null;
    const badges = getFlags(profile?.public_flags || 0, avatar);
    const loading = !presence && !unavailable;
    const status = presence?.discord_status;
    const statusLabel = status ? statusLabels[status] : loading ? 'Connecting to Discord' : 'Discord unavailable';

    return <>
        <Head><title>Social | Ege Demirkaran</title></Head>
        <main className={styles.page}>
            <div className={styles.directory}>
                <header className={styles.heading}>
                    <h1>Social</h1>
                    <p>Ege Demirkaran</p>
                </header>

                <section className={styles.tuner} aria-labelledby="social-accounts">
                    <div className={styles.band}>
                        <h2 id="social-accounts">Profiles</h2>
                        <span className={styles.ticks} aria-hidden="true" />
                        <a href="#activity" className={styles.jump}>Live activity <FiArrowDown aria-hidden="true" /></a>
                    </div>
                    <ul className={styles.stations}>
                        {accounts.map(({ platform, handle, url, Icon }) => <li key={platform}>
                            <a className={styles.station} href={url} target="_blank" rel="noreferrer">
                                <Icon className={styles.platformIcon} aria-hidden="true" />
                                <span className={styles.stationName}>{platform}</span>
                                <span className={styles.handle}>{handle}</span>
                                <span className={styles.track} aria-hidden="true"><FiArrowUpRight /></span>
                            </a>
                        </li>)}
                    </ul>
                </section>

                <section className={styles.live} aria-labelledby="activity">
                    <div className={styles.liveHeading}>
                        <h2 id="activity" tabIndex={-1}>Live activity</h2>
                        <p className={styles.status} role="status">
                            <span className={styles.statusLight} data-status={status} aria-hidden="true" />
                            {status && <span className="sr-only">Discord status: </span>}{statusLabel}
                        </p>
                    </div>
                    <div className={styles.liveContent}>
                        <div className={styles.identity}>
                            <span className={styles.avatar}>
                                {avatarSrc ? <DiscordAvatar key={avatarSrc} src={avatarSrc} /> : <FaDiscord aria-hidden="true" />}
                            </span>
                            <div className={styles.profile}>
                                {profile && <>
                                    <p className={styles.displayName}>{profile.global_name ?? profile.username}</p>
                                    <div className={styles.usernameRow}>
                                        <p className={styles.handle}>@{profile.username}</p>
                                        {guildBadge && <span className={styles.guild}>
                                            {/* eslint-disable-next-line @next/next/no-img-element -- Use the original Discord guild badge. */}
                                            <img src={guildBadge} alt="" width={12} height={12} />
                                            {guild?.tag}
                                        </span>}
                                    </div>
                                </>}
                                {badges.length > 0 && <ul className={styles.badges} aria-label="Discord badges">
                                    {badges.map(badge => <ListBadges key={badge} icon={badge} className="" />)}
                                </ul>}
                            </div>
                        </div>
                        <Activity user={presence} discordLoading={loading} discordUnavailable={unavailable} className={styles.feed} />
                    </div>
                </section>
            </div>
        </main>
    </>;
};

export default Social;
