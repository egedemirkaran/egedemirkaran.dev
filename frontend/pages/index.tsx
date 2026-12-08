
import type { NextPage } from 'next'
import { List } from '../components/List';
import { WeatherCard } from '../components/WeatherCard';
import { getAge } from '../util/utils';
import { DiRedis } from 'react-icons/di';
import { FaRust } from 'react-icons/fa';
import { SiPostgresql, SiTypescript, SiNextdotjs as SiNextDotJs, SiJavascript } from 'react-icons/si';
import { useEffect, useRef } from 'react';
import { type } from '@camwiegert/typical';

const favLangs = [
  "Rust.",7000,
  "TypeScript.",7000,
]

function FavouriteLanguages() {
    const element = useRef<HTMLSpanElement>(null);
    useEffect(() => {
        const target = element.current;
        const animatedText = document.createElement('span');
        target.replaceChildren(animatedText);
        let active = true;
        async function animate() {
            while (active) await type(animatedText, ...favLangs);
        }
        void animate();
        return () => { active = false; };
    }, []);
    return <span ref={element}/>;
}

const Home: NextPage = () =>
    <main className="text-left content-center text-3xl mx-auto space-y-12 max-w-3xl p-5 ">
        <div className="text-left" id="about">
            <h1 className="text-left text-3xl sm:text-3xl md:text-6xl underline">
                About me
            </h1>
            <p className="text-left text-2x1 font-extralight p-4">My name is Ege. I am {getAge()} years old. I'm
                interested in TypeScript & Rust.</p>
        </div>
        <div className="text-left" id="I Use">
            <h1 className="text-left text-3xl sm:text-4xl md:text-6xl underline">
                I Use
            </h1>
            <p className="text-left text-2x1 font-extralight p-4">I ❤️ working with <FavouriteLanguages/></p>
            <ul className="py-12 grid grid-cols-1 text-1x1 gap-5 sm:grid-cols-3 font-extralight">
                <List icon={FaRust} text="Rust"/>
                <List icon={SiJavascript} text="JavaScript"/>
                <List icon={SiTypescript} text="TypeScript"/>
                <List icon={SiNextDotJs} text="Next.js"/>
                <List icon={SiPostgresql} text="PostgreSQL"/>
                <List icon={DiRedis} text="Redis"/>
            </ul>
        </div>
        <WeatherCard />
    </main>

export default Home
