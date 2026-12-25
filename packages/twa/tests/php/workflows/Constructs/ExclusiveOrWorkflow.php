<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ExclusiveOrWorkflow
{
    #[WorkflowMethod('ExclusiveOr')]
    public function run(bool $first, int $second)
    {
        if ($first xor $second > 3) {
            return 'one';
        }

        return $first xor true;
    }
}
