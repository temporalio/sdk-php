<?php

declare(strict_types=1);

namespace Example\Unknown;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class InProperty
{
    private string $state = '';

    #[WorkflowMethod]
    public function run()
    {
        $monitoring = Workflow::newActivityStub(Monitoring::class, ActivityOptions::new()->withStartToCloseTimeout(5));
        $this->state = yield $monitoring->state();

        if ($this->state === 'broken') {
            throw new \Error('The state is broken');
        }
    }
}
