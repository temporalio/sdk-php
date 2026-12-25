<?php

declare(strict_types=1);

namespace App\Messages;

use Temporal\DataConverter\Type;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class InputWorkflow
{
    private int $total = 0;

    #[Workflow\SignalMethod('add')]
    public function add(int $value): void
    {
        $this->total += Workflow::getInput()->getValue(0, Type::TYPE_INT);
        $this->total += Workflow::getInput()->count();
    }

    #[WorkflowMethod('Input')]
    public function run(int $limit, string $name)
    {
        $input = Workflow::getInput();
        yield Workflow::await(fn() => $this->total > $input->getValue(0, 'int'));
        $names = [];
        for ($index = 0; $index < $input->count(); $index++) {
            $names[] = $input->getValue($index);
        }

        return [$names, $input->getValues(), $input->isEmpty(), Workflow::getInput()->getValue(1, Type::TYPE_STRING)];
    }
}
