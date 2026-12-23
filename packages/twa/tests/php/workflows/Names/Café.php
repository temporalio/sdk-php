<?php

declare(strict_types=1);

namespace App\Names;

use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Café
{
    private array $invités = [];

    #[WorkflowMethod]
    public function accueillir(): \Generator
    {
        $prêt = yield Workflow::await(fn() => $this->invités !== []);
        $invité = $this->invités[0] . $prêt;

        return 'Bonjour, ' . $invité;
    }

    #[SignalMethod]
    public function arrivé(string $prénom): void
    {
        $this->invités[] = $prénom;
    }
}
