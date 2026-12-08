import type { ReactNode } from 'react';
import type { IconType } from 'react-icons';

export interface SocialAccount {
    data: {
        siteName: string;
        color: string;
        username: string;
        url: string;
    };
    Icon: IconType;
}

export interface PropsType {
    index: number;
    label: string;
    children: ReactNode;
    id?: string;
}

export interface Pages {
    name: string;
    href: string;
}
