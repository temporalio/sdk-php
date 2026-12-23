<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

final class NamedInput
{
    public function __construct(private string $name)
    {
    }

    public function name(): string
    {
        return $this->name;
    }
}

#[WorkflowInterface]
final class AmbiguousOwnerWorkflow
{
    #[WorkflowMethod('AmbiguousOwner')]
    public function run()
    {
        $input = new NamedInput('a');
        $name = $input->name();
        $input = Workflow::newUntypedActivityStub(ActivityOptions::new()->withStartToCloseTimeout(5))->execute('claim', [$name]);
        yield Workflow::newUntypedActivityStub(ActivityOptions::new()->withStartToCloseTimeout(5))->execute('send', [$name]);

        return 'done';
    }
}
