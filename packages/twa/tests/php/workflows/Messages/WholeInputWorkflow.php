<?php

declare(strict_types=1);

namespace App\Messages;

use Temporal\DataConverter\ValuesInterface;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class WholeInputWorkflow
{
    #[WorkflowMethod('WholeInput')]
    public function run(int $limit)
    {
        $input = Workflow::getInput();
        yield Workflow::timer($this->first($input));

        return [$input->count(), $input];
    }

    private function first(ValuesInterface $values): int
    {
        return $values->getValue(0, 'int');
    }
}
