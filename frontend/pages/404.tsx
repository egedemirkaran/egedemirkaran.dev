import type { NextPage } from 'next'


const NotFound: NextPage = () =>
    <main className="py-5">
        {/* eslint-disable-next-line @next/next/no-img-element -- Preserve the original image sizing. */}
        <img src="https://http.cat/404" alt="404" className="mx-auto"/>
    </main>

export default NotFound
