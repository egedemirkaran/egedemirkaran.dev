import Link from 'next/link';
import Image from 'next/image';
import { useRouter } from 'next/router';
import { useEffect, useRef, useState } from 'react';
import { FiArrowRight, FiCheck, FiMenu, FiX } from 'react-icons/fi';
import { Spotify } from './Spotify';
import type { Pages } from '../util/typings';

export const Navbar = ({ pages }: { pages: Pages[] }) => {
    const { pathname } = useRouter();
    const menu = useRef<HTMLDialogElement>(null);
    const [menuOpen, setMenuOpen] = useState(false);

    function openMenu() {
        if (!menu.current || menu.current.open) return;
        menu.current.showModal();
        setMenuOpen(true);
    }

    useEffect(() => {
        const desktop = window.matchMedia('(min-width: 1024px)');
        function closeOnDesktop() {
            if (desktop.matches) menu.current?.close();
        }
        desktop.addEventListener('change', closeOnDesktop);
        return () => desktop.removeEventListener('change', closeOnDesktop);
    }, []);

    return <header className="flex items-center justify-between gap-2 px-4 pt-4 lg:gap-5 lg:px-5 lg:pt-5">
        <button type="button" aria-label="Open menu" aria-haspopup="dialog" aria-controls="mobile-navigation" aria-expanded={menuOpen}
            onClick={openMenu}
            className="mobile-menu-control inline-flex lg:hidden">
            Menu
            <FiMenu aria-hidden="true" />
        </button>
        <nav aria-label="Main navigation" className="hidden shrink-0 items-center gap-5 lg:flex">
            {pages.map(({ name, href }) => (
                <Link key={href} href={href} aria-current={pathname === href ? 'page' : undefined}
                    className="inline-flex min-h-11 items-center justify-center rounded-full px-3 text-2xl text-white hover:bg-white/10 focus-visible:outline focus-visible:outline-2 focus-visible:outline-sky-400">
                    {name}
                </Link>
            ))}
        </nav>
        <div className="min-w-0 flex flex-1 justify-end"><Spotify /></div>
        <dialog ref={menu} id="mobile-navigation" aria-label="Navigation menu" onClose={() => setMenuOpen(false)} className="mobile-navigation lg:hidden">
            <div className="mobile-navigation-inner">
                <div className="mobile-navigation-header">
                    <div className="mobile-navigation-brand">
                        <Image src="/avatar.png" alt="" width={36} height={36} />
                        <span>egedemirkaran.dev</span>
                    </div>
                    <button type="button" aria-label="Close menu" onClick={() => menu.current?.close()} className="mobile-menu-control inline-flex">
                        Close
                        <FiX aria-hidden="true" />
                    </button>
                </div>
                <nav aria-label="Main navigation" className="mobile-navigation-links">
                    {pages.map(({ name, href }) => {
                        const isCurrent = pathname === href;
                        const Icon = isCurrent ? FiCheck : FiArrowRight;

                        return <Link key={href} href={href} aria-current={isCurrent ? 'page' : undefined}
                            onClick={() => menu.current?.close()} className="mobile-navigation-link">
                            {name}
                            <Icon aria-hidden="true" />
                        </Link>;
                    })}
                </nav>
            </div>
        </dialog>
    </header>;
};
