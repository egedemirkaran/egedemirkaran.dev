import { FiCloud, FiCloudDrizzle, FiCloudLightning, FiCloudRain, FiCloudSnow, FiMoon, FiSun, FiWind } from 'react-icons/fi';
import { useWeather } from '../util/weather';
import styles from './WeatherCard.module.css';

const weatherIcons = {
    '01d': FiSun,
    '01n': FiMoon,
    '09': FiCloudDrizzle,
    '10': FiCloudRain,
    '11': FiCloudLightning,
    '13': FiCloudSnow,
    '50': FiWind,
};

const measurements = [
    { field: 'feelsLike', label: 'Feels like', unit: '°C' },
    { field: 'humidity', label: 'Humidity', unit: '%' },
    { field: 'windKmh', label: 'Wind', unit: ' km/h' },
] as const;

export function WeatherCard() {
    const weather = useWeather();
    const iconCode = weather?.icon ?? '';
    const iconKey = iconCode.startsWith('01') ? iconCode : iconCode.slice(0, 2);
    const Icon = weatherIcons[iconKey as keyof typeof weatherIcons] ?? FiCloud;
    const details = weather ? measurements.flatMap(({ field, label, unit }) => {
        const value = weather[field];
        return value == null ? [] : [{ label, reading: `${Math.round(value)}${unit}` }];
    }) : [];

    return (
        <section aria-label="Local weather" className={styles.card}>
            {weather === undefined ? (
                <>
                    <span className="sr-only" role="status">Loading weather</span>
                    <div className={`${styles.current} ${styles.skeleton}`} aria-hidden="true">
                        <span className={styles.temperaturePlaceholder} />
                        <span className={styles.copyPlaceholder} />
                    </div>
                    <div className={`${styles.measurements} ${styles.skeleton}`} aria-hidden="true">
                        {measurements.map(({ field }) => <span className={styles.detailPlaceholder} key={field} />)}
                    </div>
                </>
            ) : weather ? (
                <>
                    <div className={styles.current}>
                        <p className={styles.temperature}>
                            {Math.round(weather.temperature)}<span className={styles.unit}>°C</span>
                        </p>
                        <div className={styles.conditions}>
                            <Icon aria-hidden="true" className={styles.icon} />
                            <div className={styles.copy}>
                                <h2 className={styles.city}>{weather.city}</h2>
                                <p className={styles.description}>{weather.description}</p>
                            </div>
                        </div>
                    </div>
                    {details.length > 0 && (
                        <dl className={styles.measurements}>
                            {details.map(({ label, reading }) => (
                                <div key={label}>
                                    <dt>{label}</dt>
                                    <dd>{reading}</dd>
                                </div>
                            ))}
                        </dl>
                    )}
                </>
            ) : (
                <div role="status" className={styles.current}>
                    <div className={styles.conditions}>
                        <FiCloud aria-hidden="true" className={styles.icon} />
                        <p className={styles.description}>Local weather unavailable.</p>
                    </div>
                </div>
            )}
        </section>
    );
}
