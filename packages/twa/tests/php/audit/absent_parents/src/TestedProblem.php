<?php

declare(strict_types=1);

namespace Example\Absent;

use Acme\Problem;
use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class TestedProblem
{
    #[WorkflowMethod]
    public function run()
    {
        $activities = Workflow::newUntypedActivityStub(ActivityOptions::new()->withStartToCloseTimeout(5));
        try {
            throw new Late('late');
        } catch (\RuntimeException $failure) {
            if ($failure instanceof Problem) {
                yield $activities->execute('notify');
            }
        }

        return 'done';
    }
}
