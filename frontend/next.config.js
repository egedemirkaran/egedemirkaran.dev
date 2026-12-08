/** @type {import('next').NextConfig} */
const nextConfig = {
  reactStrictMode: true,
  output: process.env.NEXT_STANDALONE === '1' ? 'standalone' : undefined,
  async rewrites() {
    const backend = (process.env.BACKEND_URL || (process.env.NODE_ENV === 'development'
      ? 'http://127.0.0.1:3001'
      : '')).replace(/\/+$/, '');
    if (!backend) return [];
    return [
      { source: '/ws/spotify', destination: `${backend}/ws/spotify` },
      { source: '/api/weather', destination: `${backend}/api/weather` },
    ];
  },
};

module.exports = nextConfig;
