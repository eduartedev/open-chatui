export type ProviderModel = {
    name: string;
    vision?: boolean | null;
};

export function providerModelNames(models: ProviderModel[]): string[] {
    return models.map((model) => model.name);
}
