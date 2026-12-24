<?php

declare(strict_types=1);

namespace Example\Registered;

use Temporal\DataConverter\ValuesInterface;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Dynamic
{
    private bool $isClosed = false;

    #[WorkflowMethod]
    public function run()
    {
        Workflow::registerDynamicSignal(function (string $name, ValuesInterface $values): void {
            $this->isClosed = $name === 'close' && $values->getValue(0, 'bool');
        });
        yield Workflow::await(fn() => $this->isClosed);

        return 1;
    }
}
