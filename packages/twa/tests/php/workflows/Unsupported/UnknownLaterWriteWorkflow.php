<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

final class LaterCount
{
    public int $number = 0;
}

#[WorkflowInterface]
final class UnknownLaterWriteWorkflow
{
    #[WorkflowMethod]
    public function run($value): string
    {
        $count = new LaterCount();
        for ($round = 0; $round < 2; $round++) {
            if ($count->number === 2) {
                return 'two';
            }
            $count->number = $value;
        }

        return 'other';
    }
}
