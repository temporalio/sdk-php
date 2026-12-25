<?php

declare(strict_types=1);

namespace Example\Unknown;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class InParameter
{
    #[WorkflowMethod]
    public function run()
    {
        $monitoring = Workflow::newActivityStub(Monitoring::class, ActivityOptions::new()->withStartToCloseTimeout(5));
        $state = yield $monitoring->state();

        if ($this->isBroken($state)) {
            throw new \Error('The state is broken');
        }
    }

    private function isBroken(string $state): bool
    {
        return $state === 'broken' || $state === 'gone';
    }
}
