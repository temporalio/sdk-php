<?php

declare(strict_types=1);

namespace App\Defects;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class GeneratorPhpErrorWorkflow
{
    private int $count = 0;

    #[WorkflowMethod]
    public function run(bool $late)
    {
        if ($late) {
            yield Workflow::timer(1);
        }
        $this->count = 'wrong';

        return 7;
    }
}
