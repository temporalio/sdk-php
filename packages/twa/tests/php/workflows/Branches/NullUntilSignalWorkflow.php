<?php

declare(strict_types=1);

namespace App\Branches;

use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NullUntilSignalWorkflow
{
    private ?string $label = null;

    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::await(fn(): bool => $this->label !== null);
        yield Shop::activities()->ship();
    }

    #[SignalMethod]
    public function name(): void
    {
        $this->label = (string) Workflow::getInfo()->attempt;
    }
}
