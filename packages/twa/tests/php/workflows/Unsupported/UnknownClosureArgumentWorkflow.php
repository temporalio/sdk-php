<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnknownClosureArgumentWorkflow
{
    #[WorkflowMethod]
    public function run($value): string
    {
        $name = static fn (int $number): string => $number === 2 ? 'two' : 'other';

        return $name($value);
    }
}
