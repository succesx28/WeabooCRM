import { useState } from 'react';

import { SellerFilter } from '@/components/crm/AssigneeSelect';
import { NewOpportunityForm, OpportunityList } from '@/components/crm/Opportunities';
import { Button } from '@/components/ui/Button';
import { useDebouncedValue } from '@/hooks/useDebouncedValue';
import PanelLayout from '@/layouts/PanelLayout';
import { stage_dots, stage_labels, stages } from '@/lib/crm';

interface Props {
    can_manage: boolean;
}

export default function OpportunitiesIndex({ can_manage }: Props) {
    const [search, set_search] = useState('');
    const [assigned_user_id, set_assigned_user_id] = useState('');
    const [is_creating, set_is_creating] = useState(false);
    // One counter for the whole board: moving a card changes two columns at once.
    const [refresh_token, set_refresh_token] = useState(0);
    const debounced_search = useDebouncedValue(search);
    const refresh = () => set_refresh_token((token) => token + 1);

    return (
        <PanelLayout
            title="Oportunidades"
            actions={!is_creating && <Button onClick={() => set_is_creating(true)}>Nueva oportunidad</Button>}
        >
            {is_creating && (
                <div className="mb-6 rounded-xl border border-zinc-200 bg-white p-5">
                    <NewOpportunityForm
                        on_cancel={() => set_is_creating(false)}
                        on_created={() => {
                            set_is_creating(false);
                            refresh();
                        }}
                    />
                </div>
            )}

            <div className="mb-4 flex flex-wrap items-center gap-3">
                <input
                    type="search"
                    value={search}
                    onChange={(event) => set_search(event.target.value)}
                    placeholder="Buscar por título"
                    aria-label="Buscar oportunidades"
                    className="w-full max-w-xs rounded-md border border-zinc-300 bg-white px-3 py-1.5 text-sm"
                />
                {can_manage && <SellerFilter value={assigned_user_id} on_change={set_assigned_user_id} />}
            </div>

            <div className="grid auto-cols-[minmax(240px,1fr)] grid-flow-col gap-3 overflow-x-auto pb-4">
                {stages.map((stage) => (
                    <section
                        key={stage}
                        aria-label={stage_labels[stage]}
                        className="flex flex-col gap-2 rounded-xl bg-zinc-100/70 p-2"
                    >
                        <h2 className="flex items-center gap-2 px-1 pt-1 text-xs font-semibold text-zinc-700 uppercase">
                            <span className={`size-2 rounded-full ${stage_dots[stage]}`} />
                            {stage_labels[stage]}
                        </h2>
                        <OpportunityList
                            compact
                            filters={{ stage, search: debounced_search, assigned_user_id }}
                            refresh_token={refresh_token}
                            on_change={refresh}
                        />
                    </section>
                ))}
            </div>
        </PanelLayout>
    );
}
