<?php

declare(strict_types=1);

namespace App\Branches;

use Temporal\DataConverter\ValuesInterface;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NullInputWorkflow
{
    #[WorkflowMethod(dynamic: true)]
    public function run(ValuesInterface $input)
    {
        if ($input->getValue(0, 'string') === null) {
            yield Workflow::newUntypedActivityStub()->execute('absent');
        }
    }
}
