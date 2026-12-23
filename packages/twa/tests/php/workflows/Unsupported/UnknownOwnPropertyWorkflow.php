<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnknownOwnPropertyWorkflow
{
    private int $number = 0;

    #[WorkflowMethod]
    public function run($value): string
    {
        $this->number = $value;

        return $this->number === 2 ? 'two' : 'other';
    }
}
