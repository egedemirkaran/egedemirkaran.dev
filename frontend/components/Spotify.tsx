import { SiSpotify } from 'react-icons/si';
import { MdErrorOutline } from 'react-icons/md';
import { Puff } from 'react-loading-icons';
import { clearSongName } from '../util/utils';
import { useSpotify } from '../util/spotify';

export function Spotify() {
	const playback = useSpotify();
	const style = 'inline-flex max-w-full items-center gap-2 text-left text-xl font-bold tracking-wide text-white no-underline lg:gap-3 lg:text-2xl [&>span:first-child]:shrink-0';

	switch (playback.status) {
		case "connecting":
			return <p className={style}> <span> <Puff stroke="#06bcee" className="h-[1em] w-[1em]" /> </span> <span id="hoverAnimation" className="truncate">Connecting to Spotify</span> </p>;
		case "idle":
			return <p className={style}> <span> <SiSpotify /> </span> <span id="hoverAnimation" className="truncate">I'm not listening anything</span> </p>;
		case "playing":
			return <a target="_blank" rel="noreferrer" className={style} href={playback.song.url}> <span> <SiSpotify /> </span> <span className="break-all truncate" id="hoverAnimation"> {clearSongName(playback.song.name)} </span> </a>;
		case "error": 
			return <p className={style}> <span> <MdErrorOutline /> </span> <span id="hoverAnimation" className="truncate">Could not connect to Spotify</span> </p>;
	}
}
