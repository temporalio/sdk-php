<?php

declare(strict_types=1);

namespace App\Messages;

use Temporal\DataConverter\ValuesInterface;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

final class Ledger
{
    private array $names = [];

    public function note(string $name, ValuesInterface $values): void
    {
        $this->names[] = [$name, $values->getValue(0, 'int')];
    }

    public function change(string $name, ValuesInterface $values)
    {
        yield Workflow::timer(1);
        $this->names[] = $name;

        return \count($this->names);
    }

    public function names(): array
    {
        return $this->names;
    }

    public function answer(string $name, ValuesInterface $values): int
    {
        return \count($this->names);
    }
}

#[WorkflowInterface]
final class ForeignDynamicWorkflow
{
    #[WorkflowMethod('ForeignDynamic')]
    public function run()
    {
        $ledger = new Ledger();
        Workflow::registerDynamicSignal([$ledger, 'note']);
        Workflow::registerDynamicUpdate($ledger->change(...));
        Workflow::registerDynamicQuery($ledger->answer(...));
        yield Workflow::timer(5);

        return $ledger->names();
    }
}
