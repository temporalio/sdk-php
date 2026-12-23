<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnpackedFormatWorkflow
{
    #[WorkflowMethod('UnpackedFormat')]
    public function run(array $parts)
    {
        $label = sprintf('%s-%s', ...$parts);

        return 'done';
    }
}
