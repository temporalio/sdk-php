<?php

declare(strict_types=1);

namespace Example\Types;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Graded
{
    private string $arm = '';

    #[WorkflowMethod]
    public function run()
    {
        $grader = Workflow::newActivityStub(Grader::class, ActivityOptions::new()->withStartToCloseTimeout(10));
        $grade = yield $grader->grade();
        $this->arm = match ($grade) {
            Grade::Low => 'low',
            Grade::Middle => 'middle',
            Grade::High => 'high',
        };

        return 1;
    }
}
