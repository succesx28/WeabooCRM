import { Field, input_class } from '@/components/ui/Field';
import { useJsonResource } from '@/hooks/useJsonResource';
import type { UserSummary } from '@/types/crm';

interface AssigneeSelectProps {
    name?: string;
    label?: string;
    default_value?: number | null;
    error?: string;
    className?: string;
}

/** Who works a record. Only shown to people who may assign; sellers' records are always theirs. */
export function AssigneeSelect({
    name = 'assigned_user_id',
    label = 'Vendedor asignado',
    default_value,
    error,
    className,
}: AssigneeSelectProps) {
    const { data: members } = useJsonResource<UserSummary[]>('/panel/api/crm/assignees');

    return (
        <Field label={label} error={error} className={className}>
            <select
                name={name}
                key={members ? 'loaded' : 'loading'}
                defaultValue={default_value ?? ''}
                disabled={!members}
                className={input_class}
            >
                <option value="">Sin asignar</option>
                {members?.map((member) => (
                    <option key={member.id} value={member.id}>
                        {member.name}
                    </option>
                ))}
            </select>
        </Field>
    );
}

/** Reads the select's value as the API expects it. */
export function assignee_value(data: FormData, name = 'assigned_user_id'): number | null {
    const value = data.get(name);
    return value ? Number(value) : null;
}

/** Filters a listing by seller; for people who see every seller's records. */
export function SellerFilter({ value, on_change }: { value: string; on_change: (value: string) => void }) {
    const { data: members } = useJsonResource<UserSummary[]>('/panel/api/crm/assignees');

    return (
        <select
            value={value}
            onChange={(event) => on_change(event.target.value)}
            aria-label="Filtrar por vendedor"
            className="rounded-md border border-zinc-300 bg-white px-2 py-1.5 text-sm"
        >
            <option value="">Todos los vendedores</option>
            {members?.map((member) => (
                <option key={member.id} value={member.id}>
                    {member.name}
                </option>
            ))}
        </select>
    );
}
