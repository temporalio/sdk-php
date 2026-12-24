<?php

declare(strict_types=1);

namespace App\Semantics;

use App\Branches\Shop;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CapturedGeneratorWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shipping = $this->ship();
        $ship = function () use ($shipping) {
            yield $shipping;
        };
        yield $ship();
        yield $ship();
    }

    private function ship()
    {
        yield Shop::activities()->ship();
    }
}
