<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

final class ReturnedCount
{
    public int $number = 0;
}

#[WorkflowInterface]
final class UnknownReturnedObjectWorkflow
{
    #[WorkflowMethod]
    public function run($value): string
    {
        return $this->count($value)->number === 2 ? 'two' : 'other';
    }

    private function count($count): ReturnedCount
    {
        return $count;
    }
}
