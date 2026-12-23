<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

final class WrittenCount
{
    public int $number = 0;
}

#[WorkflowInterface]
final class UnknownObjectPropertyWorkflow
{
    #[WorkflowMethod]
    public function run($value): string
    {
        $count = new WrittenCount();
        $count->number = $value;

        return $count->number === 2 ? 'two' : 'other';
    }
}
