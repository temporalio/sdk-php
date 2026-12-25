<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NullsafeCallWorkflow
{
    private int $calls = 0;

    #[WorkflowMethod('NullsafeCall')]
    public function run(bool $known)
    {
                yield Workflow::timer(1);

                return [$this->find($known)?->label(), $this->find($known)?->label() ?? 'none', $this->calls];
    }

    private function find(bool $known): ?Label
    {
        $this->calls++;

        return $known ? new Label('a') : null;
    }
}
