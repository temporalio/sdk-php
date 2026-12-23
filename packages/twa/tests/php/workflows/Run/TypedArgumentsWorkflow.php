<?php

declare(strict_types=1);

namespace App\Run;

use App\Dto\Priority;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class TypedArgumentsWorkflow
{
    #[WorkflowMethod('TypedArguments')]
    public function f(int $count, bool $active, array $items, ?string $note, Priority $priority)
    {
        return [$count, $active, $items, $note, $priority === Priority::Low];
    }
}
