<?php

declare(strict_types=1);

namespace App\State;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class SameAnswerWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $count = Workflow::getInfo()->attempt === 1 ? 1 : 0;
        $id = yield Workflow::uuid();
        $count += $id->toString() === 'id' ? 10 : 0;
        yield Workflow::timer(1);
        $count += Workflow::getInfo()->attempt === 1 ? 1 : 0;
        $count += $id->toString() === 'id' ? 10 : 0;

        return $count;
    }
}
