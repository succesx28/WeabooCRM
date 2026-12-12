interface SkeletonProps {
    className?: string;
}

export function Skeleton({ className = '' }: SkeletonProps) {
    return <div aria-hidden className={`animate-pulse rounded-md bg-zinc-200/80 ${className}`} />;
}

interface TableSkeletonProps {
    columns: number;
    rows?: number;
}

export function TableSkeleton({ columns, rows = 6 }: TableSkeletonProps) {
    return (
        <tbody aria-busy="true" aria-label="Cargando">
            {Array.from({ length: rows }, (_, row) => (
                <tr key={row} className="border-t border-zinc-100">
                    {Array.from({ length: columns }, (_, column) => (
                        <td key={column} className="px-4 py-3.5">
                            <Skeleton className={column === 0 ? 'h-4 w-40' : 'h-4 w-24'} />
                        </td>
                    ))}
                </tr>
            ))}
        </tbody>
    );
}

export function CardSkeleton() {
    return (
        <div className="rounded-xl border border-zinc-200 bg-white p-5">
            <Skeleton className="h-3 w-24" />
            <Skeleton className="mt-4 h-7 w-16" />
        </div>
    );
}
