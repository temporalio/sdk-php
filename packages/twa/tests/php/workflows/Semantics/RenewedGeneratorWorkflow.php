<?php

declare(strict_types=1);

namespace App\Semantics;

use App\Branches\Shop;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class RenewedGeneratorWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shipping = $this->ship();
        yield $shipping;
        $shipping = $this->ship();
        yield $shipping;
    }

    private function ship()
    {
        yield Shop::activities()->ship();
    }
}
