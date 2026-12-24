<?php

declare(strict_types=1);

namespace App\Attack;

use App\Branches\Shop;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class LibraryCartWorkflow
{
    private LibraryCart $cart;

    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $this->cart = new LibraryCart(\Carbon\Carbon::parse('2026-01-02'));
        if ($this->cart->day->month > 1) {
            return;
        }
        \Carbon\Carbon::setLocale('de');
        if ($this->cart->day->month > 1) {
            yield $shop->ship();
        }
    }
}
