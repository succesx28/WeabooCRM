import type { UserSummary } from '@/types/crm';

export type TaskStatus = 'todo' | 'in_progress' | 'done' | 'cancelled';
export type TaskPriority = 'low' | 'medium' | 'high' | 'urgent';
export type RelatedType = 'customer' | 'lead' | 'opportunity' | 'order';
export type TaskAction =
    | 'created'
    | 'status_changed'
    | 'reassigned'
    | 'priority_changed'
    | 'due_date_changed'
    | 'edited'
    | 'commented';

export interface Task {
    id: number;
    title: string;
    description: string | null;
    status: TaskStatus;
    priority: TaskPriority;
    assignee: UserSummary;
    creator: UserSummary | null;
    due_at: string | null;
    completed_at: string | null;
    is_overdue: boolean;
    related: { type: RelatedType; id: number; label: string } | null;
    can_edit: boolean;
    created_at: string;
}

export interface TaskComment {
    id: number;
    comment: string;
    author_name: string | null;
    created_at: string;
}

export interface TaskLogEntry {
    action: TaskAction;
    details: Record<string, unknown> | null;
    author_name: string | null;
    created_at: string;
}

export interface TaskCounts {
    open: number;
    overdue: number;
    done_this_week: number;
}

export interface TaskStats extends TaskCounts {
    workload: (TaskCounts & { user: UserSummary })[] | null;
}
