<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnknownValueWorkflow
{
    private int $reference = 0;

    #[WorkflowMethod('UnknownValue')]
    public function run()
    {
        $this->reference = yield Workflow::sideEffect(static fn(): int => \random_int(1, 1000));

        return 'done';
    }
}
