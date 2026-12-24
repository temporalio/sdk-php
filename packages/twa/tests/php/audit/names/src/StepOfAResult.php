<?php

declare(strict_types=1);

namespace Example\Names;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class StepOfAResult
{
    private const STEPS = ['card' => ['activity' => 'charge'], 'bill' => ['activity' => 'invoice']];

    #[WorkflowMethod]
    public function run()
    {
        $activities = Workflow::newUntypedActivityStub(ActivityOptions::new()->withStartToCloseTimeout(5));
        $kind = yield $activities->execute('kind');
        yield $activities->execute(self::STEPS[$kind]['activity']);

        return 'done';
    }
}
