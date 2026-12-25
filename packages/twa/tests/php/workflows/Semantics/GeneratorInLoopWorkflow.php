<?php

declare(strict_types=1);

namespace App\Semantics;

use App\Branches\Shop;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class GeneratorInLoopWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shipping = $this->ship();
        for ($round = 0; $round < 2; $round++) {
            yield $shipping;
        }
    }

    private function ship()
    {
        yield Shop::activities()->ship();
    }
}
