import { SiSpotify } from 'react-icons/si';
import { MdErrorOutline } from 'react-icons/md';
import { Puff } from 'react-loading-icons';
import { clearSongName } from '../util/utils';
import { useSpotify } from '../util/spotify';

export function Spotify() {
	const playback = useSpotify();
	const style = 'inline-flex max-w-full items-center gap-2 text-left text-xl font-bold tracking-wide text-white no-underline lg:gap-3 lg:text-2xl';

	switch (playback.status) {
		case "connecting":
			return (
				<p className={style}>
					<span id="hoverAnimation" className="truncate">Connecting to Spotify</span>
					<span className="shrink-0" aria-hidden="true"><Puff stroke="#06bcee" className="h-[1em] w-[1em]" /></span>
				</p>
			);
		case "idle":
			return <p className={style}> <span id="hoverAnimation" className="truncate">I'm not listening anything</span> <span className="shrink-0"> <SiSpotify aria-hidden="true" /> </span> </p>;
		case "playing":
			return (
				<a target="_blank" rel="noreferrer" className={style} href={playback.song.url}>
					<span id="hoverAnimation" className="truncate">{clearSongName(playback.song.name)}</span>
					<span className="shrink-0"><SiSpotify aria-hidden="true" /></span>
				</a>
			);
		case "error":
			return (
				<p className={style}>
					<span id="hoverAnimation" className="truncate">Could not connect to Spotify</span>
					<span className="shrink-0"><MdErrorOutline aria-hidden="true" /></span>
				</p>
			);
	}
}
